//! A late-bound `IDispatch` and a `VARIANT` this code owns: the two pieces
//! of `COM` that Word's object model is called through.

#![expect(
    unsafe_code,
    reason = "COM is an unsafe system API, wrapped in the smallest safe seams"
)]

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{
    DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS,
    IDispatch,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{
    VARENUM, VARIANT, VARIANT_0_0, VT_BOOL, VT_BSTR, VT_DISPATCH, VT_I2, VT_I4, VT_I8, VT_R8,
    VariantClear,
};
use windows::core::{BSTR, GUID, HSTRING, PCWSTR};

use crate::error::OfficeError;

/// A late-bound `IDispatch`: properties, methods and named arguments.
pub(super) struct Dispatch {
    inner: IDispatch,
}

impl Dispatch {
    /// Wraps the interface Word returned.
    #[must_use]
    pub(super) fn from_dispatch(inner: IDispatch) -> Self {
        Self { inner }
    }

    /// Reads a property with no arguments.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word does not know the property or refuses it.
    pub(super) fn get(&self, name: &str) -> Result<Value, OfficeError> {
        let id = self.dispid(name)?;
        self.invoke(id, DISPATCH_PROPERTYGET, Vec::new(), Vec::new())
    }

    /// Calls a method with positional arguments.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word does not know the method or refuses it.
    pub(super) fn call(&self, name: &str, positional: Vec<Value>) -> Result<Value, OfficeError> {
        let id = self.dispid(name)?;
        self.invoke(id, DISPATCH_METHOD, positional, Vec::new())
    }

    /// Calls a method with named arguments, as `VBA`'s `Find.Execute` expects.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word does not know the method or an argument
    /// name, or refuses the call.
    pub(super) fn call_named(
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
    /// `OfficeError::Word` when Word does not know the property or refuses
    /// the value.
    pub(super) fn put(&self, name: &str, value: Value) -> Result<(), OfficeError> {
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
        resolved
            .map_err(|error| OfficeError::Word(format!("Word does not know {name}: {error}")))?;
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

        let c_args = u32::try_from(arguments.len())
            .map_err(|_too_many| OfficeError::Word("too many arguments for Word".to_owned()))?;
        let c_named = u32::try_from(named_count)
            .map_err(|_too_many| OfficeError::Word("too many named arguments".to_owned()))?;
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
        let mut result = Value::empty();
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
        completed.map_err(|error| OfficeError::Word(format!("Word refused the call: {error}")))?;
        Ok(result)
    }
}

/// A `VARIANT` this code owns, cleared exactly once when it is dropped.
#[repr(transparent)]
pub(super) struct Value(VARIANT);

impl Drop for Value {
    fn drop(&mut self) {
        // A drop cannot report an error, and `VariantClear` only refuses an
        // unknown type: the outcome is deliberately dropped.
        // SAFETY: `self.0` is a VARIANT this value owns, cleared once here.
        drop(unsafe { VariantClear(&raw mut self.0) });
    }
}

impl Value {
    fn empty() -> Self {
        Self(VARIANT::default())
    }

    #[must_use]
    pub(super) fn string(text: &str) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_BSTR,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.bstrVal = ManuallyDrop::new(BSTR::from(text));
        Self::wrap(inner)
    }

    #[must_use]
    pub(super) fn boolean(on: bool) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_BOOL,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.boolVal = VARIANT_BOOL::from(on);
        Self::wrap(inner)
    }

    #[must_use]
    pub(super) fn integer(value: i32) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_I4,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.lVal = value;
        Self::wrap(inner)
    }

    #[must_use]
    pub(super) fn number(value: f64) -> Self {
        let mut inner = VARIANT_0_0 {
            vt: VT_R8,
            ..VARIANT_0_0::default()
        };
        // The union is written with the type its tag names.
        inner.Anonymous.dblVal = value;
        Self::wrap(inner)
    }

    /// Wraps a filled variant in the owned value.
    fn wrap(inner: VARIANT_0_0) -> Self {
        let mut variant = VARIANT::default();
        // `inner` is a complete variant, moved into the union.
        variant.Anonymous.Anonymous = ManuallyDrop::new(inner);
        Self(variant)
    }

    fn as_mut_ptr(&mut self) -> *mut VARIANT {
        std::ptr::addr_of_mut!(self.0)
    }

    fn variant_type(&self) -> VARENUM {
        // SAFETY: reading the tag of a VARIANT this value owns.
        unsafe { self.0.Anonymous.Anonymous.vt }
    }

    /// Reads the value as text.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when the value is not a string.
    pub(super) fn text(&self) -> Result<String, OfficeError> {
        if self.variant_type() != VT_BSTR {
            return Err(self.wrong_type());
        }
        // SAFETY: the tag says the union holds a BSTR.
        let text = unsafe { &*self.0.Anonymous.Anonymous.Anonymous.bstrVal };
        Ok(text.to_string())
    }

    /// Reads the value as a boolean.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when the value is not a boolean.
    pub(super) fn truth(&self) -> Result<bool, OfficeError> {
        match self.variant_type() {
            // SAFETY: the tag says the union holds the value read.
            VT_BOOL => Ok(unsafe { self.0.Anonymous.Anonymous.Anonymous.boolVal }.as_bool()),
            // SAFETY: the tag says the union holds a long.
            VT_I4 => Ok(unsafe { self.0.Anonymous.Anonymous.Anonymous.lVal } != 0),
            _ => Err(self.wrong_type()),
        }
    }

    /// Reads the value as an integer.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when the value is not an integer, or is too large.
    pub(super) fn count(&self) -> Result<i32, OfficeError> {
        match self.variant_type() {
            // SAFETY: the tag says the union holds the value read.
            VT_I4 => Ok(unsafe { self.0.Anonymous.Anonymous.Anonymous.lVal }),
            // SAFETY: the tag says the union holds a short.
            VT_I2 => Ok(i32::from(unsafe {
                self.0.Anonymous.Anonymous.Anonymous.iVal
            })),
            // SAFETY: the tag says the union holds a 64-bit integer.
            VT_I8 => i32::try_from(unsafe { self.0.Anonymous.Anonymous.Anonymous.llVal }).map_err(
                |_out_of_range| {
                    OfficeError::Word("Word returned a number that is too large".to_owned())
                },
            ),
            _ => Err(self.wrong_type()),
        }
    }

    /// Reads the value as an object.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when the value is not an object.
    pub(super) fn object(&self) -> Result<Dispatch, OfficeError> {
        if self.variant_type() != VT_DISPATCH {
            return Err(self.wrong_type());
        }
        // SAFETY: the tag says the union holds an interface pointer.
        let pointed = unsafe { &*self.0.Anonymous.Anonymous.Anonymous.pdispVal };
        pointed
            .as_ref()
            .map(|dispatch| Dispatch {
                inner: dispatch.clone(),
            })
            .ok_or_else(|| OfficeError::Word("Word returned no object".to_owned()))
    }

    fn wrong_type(&self) -> OfficeError {
        OfficeError::Word(format!(
            "Word returned a value of type {}",
            self.variant_type().0
        ))
    }
}
