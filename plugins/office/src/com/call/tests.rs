use std::mem::ManuallyDrop;

use windows::Win32::System::Variant::{VARIANT, VARIANT_0_0, VT_DISPATCH};
use windows::core::BSTR;

use super::Value;

#[test]
fn each_value_is_read_back_as_it_was_given() {
    for text in ["", "Bonjour", "été, naïve 👋", "deux\r\nlignes"] {
        assert_eq!(Value::string(text).text().unwrap(), text);
    }
    // An application may answer an empty text as a null string.
    assert_eq!(Value::of(BSTR::new()).text().unwrap(), "");
    assert!(Value::boolean(true).truth().unwrap());
    assert!(!Value::boolean(false).truth().unwrap());
    assert!(Value::integer(-1).truth().unwrap());
    assert_eq!(Value::integer(i32::MIN).count().unwrap(), i32::MIN);
    assert_eq!(Value::of(-7_i16).count().unwrap(), -7);
    assert_eq!(Value::of(12_i64).count().unwrap(), 12);
    assert!(Value::of(i64::MAX).count().is_err());
}

/// Windows' readers would convert each of these.
#[test]
fn a_value_of_another_type_is_refused_never_converted() {
    assert!(Value::string("12").count().is_err());
    assert!(Value::string("true").truth().is_err());
    assert!(Value::integer(12).text().is_err());
    assert!(Value::number(1.0).count().is_err());
    assert!(Value::boolean(true).count().is_err());
    assert!(Value::integer(1).optional_object().is_err());
    assert!(Value::empty("Word").text().is_err());
}

#[test]
fn nothing_is_no_object() {
    assert!(Value::empty("Word").optional_object().unwrap().is_none());
    assert!(Value::empty("Word").object().is_err());
    // A search that finds nothing answers an object that is null.
    let mut null = VARIANT_0_0 {
        vt: VT_DISPATCH,
        ..VARIANT_0_0::default()
    };
    null.Anonymous.pdispVal = ManuallyDrop::new(None);
    let mut answer = VARIANT::default();
    answer.Anonymous.Anonymous = ManuallyDrop::new(null);
    assert!(Value::of(answer).optional_object().unwrap().is_none());
}
