//! A late-bound `IDispatch` and a `VARIANT` this code owns: the members Word,
//! `PowerPoint` and Excel are called through, and the values they take.

use windows::Win32::System::Com::{
    DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS,
    IDispatch,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{
    VARIANT, VT_BOOL, VT_BSTR, VT_DISPATCH, VT_EMPTY, VT_I2, VT_I4, VT_I8, VT_NULL,
};
use windows::core::{BSTR, GUID, HSTRING, PCWSTR};

use crate::error::OfficeError;

/// A late-bound `IDispatch`: properties, methods and named arguments.
pub(crate) struct Dispatch {
    /// The application this object belongs to, for a refusal.
    app: &'static str,
    inner: IDispatch,
}

impl Dispatch {
    /// Wraps the interface an application returned.
    #[must_use]
    pub(super) fn from_dispatch(app: &'static str, inner: IDispatch) -> Self {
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
        // `Invoke` reads an array of `VARIANT`: a `Value` holds more than one.
        let mut arguments: Vec<VARIANT> = Vec::with_capacity(named_count + positional.len());
        let mut named_ids: Vec<i32> = Vec::with_capacity(named_count);
        for (named_id, value) in named {
            named_ids.push(named_id);
            arguments.push(value.inner);
        }
        arguments.extend(positional.into_iter().rev().map(|value| value.inner));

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
                arguments.as_mut_ptr()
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

/// A `VARIANT` this code owns: `windows` clears it when it is dropped, and
/// reads it. Its readers convert (the text « 12 » reads as 12), so each one
/// here checks the type first and refuses any other.
pub(crate) struct Value {
    /// The application the value came from, or will go to.
    app: &'static str,
    inner: VARIANT,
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
        Self::of(text)
    }

    #[must_use]
    pub(crate) fn boolean(on: bool) -> Self {
        Self::of(on)
    }

    #[must_use]
    pub(crate) fn integer(value: i32) -> Self {
        Self::of(value)
    }

    #[must_use]
    pub(crate) fn number(value: f64) -> Self {
        Self::of(value)
    }

    /// A value for a call, of no application yet.
    fn of(value: impl Into<VARIANT>) -> Self {
        Self {
            app: "Office",
            inner: value.into(),
        }
    }

    fn as_mut_ptr(&mut self) -> *mut VARIANT {
        std::ptr::addr_of_mut!(self.inner)
    }

    /// Reads the value as text.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not a string.
    pub(crate) fn text(&self) -> Result<String, OfficeError> {
        match self.inner.vt() {
            VT_BSTR => BSTR::try_from(&self.inner)
                .map(|text| text.to_string())
                .map_err(|error| self.unreadable(&error)),
            _ => Err(self.wrong_type()),
        }
    }

    /// Reads the value as a boolean.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not a boolean.
    pub(crate) fn truth(&self) -> Result<bool, OfficeError> {
        match self.inner.vt() {
            VT_BOOL => bool::try_from(&self.inner).map_err(|error| self.unreadable(&error)),
            VT_I4 => i32::try_from(&self.inner)
                .map(|value| value != 0)
                .map_err(|error| self.unreadable(&error)),
            _ => Err(self.wrong_type()),
        }
    }

    /// Reads the value as an integer.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when the value is not an integer, or is too large.
    pub(crate) fn count(&self) -> Result<i32, OfficeError> {
        match self.inner.vt() {
            VT_I2 | VT_I4 => i32::try_from(&self.inner).map_err(|error| self.unreadable(&error)),
            VT_I8 => {
                let wide = i64::try_from(&self.inner).map_err(|error| self.unreadable(&error))?;
                i32::try_from(wide).map_err(|_out_of_range| OfficeError::App {
                    app: self.app,
                    message: "returned a number that is too large".to_owned(),
                })
            }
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
        match self.inner.vt() {
            VT_EMPTY | VT_NULL => Ok(None),
            // The type is an object: the only refusal left is a null one,
            // which is `Nothing`.
            VT_DISPATCH => Ok(IDispatch::try_from(&self.inner).ok().map(|inner| Dispatch {
                app: self.app,
                inner,
            })),
            _ => Err(self.wrong_type()),
        }
    }

    fn wrong_type(&self) -> OfficeError {
        OfficeError::App {
            app: self.app,
            message: format!("returned a value of type {}", self.inner.vt().0),
        }
    }
    fn unreadable(&self, error: &windows::core::Error) -> OfficeError {
        OfficeError::App {
            app: self.app,
            message: format!("returned a value that cannot be read: {error}"),
        }
    }
}

#[cfg(test)]
mod tests;
