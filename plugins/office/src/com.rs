//! A late-bound `IDispatch` and a `VARIANT` this code owns: the pieces of
//! `COM` that Word, `PowerPoint` and Excel are called through.

#![expect(
    unsafe_code,
    reason = "COM is an unsafe system API, wrapped in the smallest safe seams"
)]

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{
    CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DISPATCH_FLAGS,
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, IDispatch,
};
use windows::Win32::System::Ole::{DISPID_PROPERTYPUT, GetActiveObject};
use windows::Win32::System::Variant::{
    VARENUM, VARIANT, VARIANT_0_0, VT_BOOL, VT_BSTR, VT_DISPATCH, VT_EMPTY, VT_I2, VT_I4, VT_I8,
    VT_NULL, VT_R8, VariantClear,
};
use windows::core::{BSTR, GUID, HSTRING, IUnknown, Interface, PCWSTR};

use crate::error::OfficeError;

/// `MK_E_UNAVAILABLE`: no running application in the Running Object Table.
const MK_E_UNAVAILABLE: i32 = i32::from_ne_bytes(0x8004_01E3_u32.to_ne_bytes());

/// Runs `work` in a `COM` apartment of its own, over the running `progid`.
///
/// `app` names the application in a refusal, for example `Word`. The
/// application's objects never leave the thread that reached them (JAR-26).
pub(crate) fn with_app<T>(
    progid: &str,
    app: &'static str,
    work: impl FnOnce(&Dispatch) -> Result<T, OfficeError>,
) -> Result<T, OfficeError> {
    let _apartment = Apartment::init(app)?;
    let application = active_object(progid, app)?;
    work(&application)
}

/// A `COM` apartment, released when the call ends, errors and panics included.
struct Apartment;

impl Apartment {
    fn init(app: &'static str) -> Result<Self, OfficeError> {
        // SAFETY: no reserved value, and the apartment is released by `Drop`.
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        initialized.ok().map_err(|error| OfficeError::App {
            app,
            message: format!("COM could not start: {error}"),
        })?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this thread initialized COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}

/// The running application, through its automation interface.
fn active_object(name: &str, app: &'static str) -> Result<Dispatch, OfficeError> {
    let progid = HSTRING::from(name);
    // SAFETY: `progid` is a wide string that lives for the call.
    let clsid = unsafe { CLSIDFromProgID(&progid) }.map_err(|error| OfficeError::App {
        app,
        message: format!("{name} is not registered: {error}"),
    })?;
    let mut unknown: Option<IUnknown> = None;
    // SAFETY: `clsid` is valid and `unknown` is a valid out parameter.
    unsafe { GetActiveObject(&raw const clsid, None, &raw mut unknown) }.map_err(|error| {
        if error.code().0 == MK_E_UNAVAILABLE {
            OfficeError::NotRunning(app)
        } else {
            OfficeError::App {
                app,
                message: format!("cannot be reached: {error}"),
            }
        }
    })?;
    let unknown = unknown.ok_or(OfficeError::NotRunning(app))?;
    let dispatch: IDispatch = unknown.cast().map_err(|error| OfficeError::App {
        app,
        message: format!("its automation interface is missing: {error}"),
    })?;
    Ok(Dispatch::from_dispatch(app, dispatch))
}

/// A late-bound `IDispatch`: properties, methods and named arguments.
pub(crate) struct Dispatch {
    /// The application this object belongs to, for a refusal.
    app: &'static str,
    inner: IDispatch,
}

impl Dispatch {
    /// Wraps the interface an application returned.
    #[must_use]
    fn from_dispatch(app: &'static str, inner: IDispatch) -> Self {
        Self { app, inner }
    }

    /// Reads a property with no arguments.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the application does not know the property or
    /// refuses it.
    pub(crate) fn get(&self, name: &str) -> Result<Value, OfficeError> {
        let id = self.dispid(name)?;
        self.invoke(id, DISPATCH_PROPERTYGET, Vec::new(), Vec::new())
    }

    /// Reads a property with arguments, as Excel's `Range` takes.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the application does not know the property or
    /// refuses it.
    pub(crate) fn get_with(
        &self,
        name: &str,
        positional: Vec<Value>,
    ) -> Result<Value, OfficeError> {
        let id = self.dispid(name)?;
        self.invoke(id, DISPATCH_PROPERTYGET, positional, Vec::new())
    }

    /// Calls a method with positional arguments.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the application does not know the method or
    /// refuses it.
    pub(crate) fn call(&self, name: &str, positional: Vec<Value>) -> Result<Value, OfficeError> {
        let id = self.dispid(name)?;
        self.invoke(id, DISPATCH_METHOD, positional, Vec::new())
    }

    /// Calls a method with named arguments, as `VBA`'s `Find.Execute` expects.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the application does not know the method or an
    /// argument name, or refuses the call.
    pub(crate) fn call_named(
        &self,
        name: &str,
        named: Vec<(&str, Value)>,
    ) -> Result<Value, OfficeError> {
        let id = self.dispid(name)?;
        let mut resolved = Vec::with_capacity(named.len());
        for (argument, value) in named {
            resolved.push((self.dispid(argument)?, value));
        }
        self.invoke(id, DISPATCH_METHOD, Vec::new(), resolved)
    }

    /// Writes a property.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the application does not know the property or
    /// refuses the value.
    pub(crate) fn put(&self, name: &str, value: Value) -> Result<(), OfficeError> {
        let id = self.dispid(name)?;
        self.invoke(
            id,
            DISPATCH_PROPERTYPUT,
            Vec::new(),
            vec![(DISPID_PROPERTYPUT, value)],
        )?;
        Ok(())
    }

    /// Resolves a member's name to its dispatch id.
    fn dispid(&self, name: &str) -> Result<i32, OfficeError> {
        let wide = HSTRING::from(name);
        let pointers = [PCWSTR::from_raw(wide.as_ptr())];
        let mut id = 0_i32;
        // SAFETY: `pointers` holds one valid wide string for the call, and
        // `id` is a valid out parameter.
        let resolved = unsafe {
            self.inner
                .GetIDsOfNames(&GUID::zeroed(), pointers.as_ptr(), 1, 0, &raw mut id)
        };
        resolved.map_err(|error| OfficeError::App {
            app: self.app,
            message: format!("does not know {name}: {error}"),
        })?;
        Ok(id)
    }

    /// Calls one member, with named arguments first and positional arguments
    /// reversed, as `DISPPARAMS` requires.
    fn invoke(
        &self,
        id: i32,
        flags: DISPATCH_FLAGS,
        positional: Vec<Value>,
        named: Vec<(i32, Value)>,
    ) -> Result<Value, OfficeError> {
        let named_count = named.len();
        let mut arguments: Vec<Value> = Vec::with_capacity(named_count + positional.len());
        let mut named_ids: Vec<i32> = Vec::with_capacity(named_count);
        for (named_id, value) in named {
            named_ids.push(named_id);
            arguments.push(value);
        }
        arguments.extend(positional.into_iter().rev());

        let c_args = u32::try_from(arguments.len()).map_err(|_too_many| OfficeError::App {
            app: self.app,
            message: "too many arguments".to_owned(),
        })?;
        let c_named = u32::try_from(named_count).map_err(|_too_many| OfficeError::App {
            app: self.app,
            message: "too many named arguments".to_owned(),
        })?;
        let params = DISPPARAMS {
            rgvarg: if arguments.is_empty() {
                std::ptr::null_mut()
            } else {
                arguments.as_mut_ptr().cast()
            },
            rgdispidNamedArgs: if named_ids.is_empty() {
                std::ptr::null_mut()
            } else {
                named_ids.as_mut_ptr()
            },
            cArgs: c_args,
            cNamedArgs: c_named,
        };
        let mut result = Value::empty(self.app);
        // SAFETY: the arguments and their dispatch ids live until the call
        // returns, and `result` is a valid out parameter.
        let completed = unsafe {
            self.inner.Invoke(
                id,
                &GUID::zeroed(),
                0,
                flags,
                &raw const params,
                Some(result.as_mut_ptr()),
                None,
                None,
            )
        };
        completed.map_err(|error| OfficeError::App {
            app: self.app,
            message: format!("refused the call: {error}"),
        })?;
        Ok(result)
    }
}

/// A `VARIANT` this code owns, cleared exactly once when it is dropped.
pub(crate) struct Value {
    /// The application the value came from, or will go to.
    app: &'static str,
    inner: VARIANT,
}

impl Drop for Value {
    fn drop(&mut self) {
        // A drop cannot report an error, and `VariantClear` only refuses an
        // unknown type: the outcome is deliberately dropped.
        // SAFETY: `self.inner` is a VARIANT this value owns, cleared once here.
        drop(unsafe { VariantClear(&raw mut self.inner) });
    }
}

impl Value {
    fn empty(app: &'static str) -> Self {
        Self {
            app,
            inner: VARIANT::default(),
        }
    }

    #[must_use]
    pub(crate) fn string(text: &str) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_BSTR,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.bstrVal = ManuallyDrop::new(BSTR::from(text));
        Self::wrap("Office", inner)
    }

    #[must_use]
    pub(crate) fn boolean(on: bool) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_BOOL,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.boolVal = VARIANT_BOOL::from(on);
        Self::wrap("Office", inner)
    }

    #[must_use]
    pub(crate) fn integer(value: i32) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_I4,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.lVal = value;
        Self::wrap("Office", inner)
    }

    #[must_use]
    pub(crate) fn number(value: f64) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_R8,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.dblVal = value;
        Self::wrap("Office", inner)
    }

    /// Wraps a filled variant in the owned value.
    fn wrap(app: &'static str, inner: VARIANT_0_0) -> Self {
        let mut variant = VARIANT::default();
        // `inner` is a complete variant, moved into the union.
        variant.Anonymous.Anonymous = ManuallyDrop::new(inner);
        Self {
            app,
            inner: variant,
        }
    }

    fn as_mut_ptr(&mut self) -> *mut VARIANT {
        std::ptr::addr_of_mut!(self.inner)
    }

    fn variant_type(&self) -> VARENUM {
        // SAFETY: reading the tag of a VARIANT this value owns.
        unsafe { self.inner.Anonymous.Anonymous.vt }
    }

    /// Reads the value as text.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not a string.
    pub(crate) fn text(&self) -> Result<String, OfficeError> {
        if self.variant_type() != VT_BSTR {
            return Err(self.wrong_type());
        }
        // SAFETY: the tag says the union holds a BSTR.
        let text = unsafe { &*self.inner.Anonymous.Anonymous.Anonymous.bstrVal };
        Ok(text.to_string())
    }

    /// Reads the value as a boolean.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not a boolean.
    pub(crate) fn truth(&self) -> Result<bool, OfficeError> {
        match self.variant_type() {
            // SAFETY: the tag says the union holds the value read.
            VT_BOOL => Ok(unsafe { self.inner.Anonymous.Anonymous.Anonymous.boolVal }.as_bool()),
            // SAFETY: the tag says the union holds a long.
            VT_I4 => Ok(unsafe { self.inner.Anonymous.Anonymous.Anonymous.lVal } != 0),
            _ => Err(self.wrong_type()),
        }
    }

    /// Reads the value as an integer.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not an integer, or is too large.
    pub(crate) fn count(&self) -> Result<i32, OfficeError> {
        match self.variant_type() {
            // SAFETY: the tag says the union holds the value read.
            VT_I4 => Ok(unsafe { self.inner.Anonymous.Anonymous.Anonymous.lVal }),
            // SAFETY: the tag says the union holds a short.
            VT_I2 => Ok(i32::from(unsafe {
                self.inner.Anonymous.Anonymous.Anonymous.iVal
            })),
            // SAFETY: the tag says the union holds a 64-bit integer.
            VT_I8 => i32::try_from(unsafe { self.inner.Anonymous.Anonymous.Anonymous.llVal })
                .map_err(|_out_of_range| OfficeError::App {
                    app: self.app,
                    message: "returned a number that is too large".to_owned(),
                }),
            _ => Err(self.wrong_type()),
        }
    }

    /// Reads the value as an object.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not an object.
    pub(crate) fn object(&self) -> Result<Dispatch, OfficeError> {
        self.optional_object()?.ok_or_else(|| self.wrong_type())
    }

    /// The object this value holds, or `None` for `Nothing`: what an
    /// application answers when a search finds nothing.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is neither an object nor empty.
    pub(crate) fn optional_object(&self) -> Result<Option<Dispatch>, OfficeError> {
        match self.variant_type() {
            VT_EMPTY | VT_NULL => Ok(None),
            VT_DISPATCH => {
                // SAFETY: the tag says the union holds an interface pointer.
                let pointed = unsafe { &*self.inner.Anonymous.Anonymous.Anonymous.pdispVal };
                Ok(pointed.as_ref().map(|dispatch| Dispatch {
                    app: self.app,
                    inner: dispatch.clone(),
                }))
            }
            _ => Err(self.wrong_type()),
        }
    }

    fn wrong_type(&self) -> OfficeError {
        OfficeError::App {
            app: self.app,
            message: format!("returned a value of type {}", self.variant_type().0),
        }
    }
}
