use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSIDFromProgID, CoCreateInstance, IDispatch,
};
use windows::core::HSTRING;

use super::{Apartment, Dispatch, Value};

/// Windows' own dictionary, a late-bound object as Word's are: the calls are
/// tested for real where no Office is installed.
fn dictionary() -> Dispatch {
    let progid = HSTRING::from("Scripting.Dictionary");
    // SAFETY: `progid` is a wide string that lives for the call.
    let clsid = unsafe { CLSIDFromProgID(&progid) }.unwrap();
    // SAFETY: COM is started on this thread, and `clsid` lives for the call.
    let object: IDispatch =
        unsafe { CoCreateInstance(&raw const clsid, None, CLSCTX_INPROC_SERVER) }.unwrap();
    Dispatch::from_dispatch("Dictionary", object)
}

#[test]
fn arguments_reach_a_real_object_in_their_order() {
    let _apartment = Apartment::init("Dictionary").unwrap();
    let dictionary = dictionary();
    for (key, value) in [("clé", "été"), ("vide", "")] {
        dictionary
            .call("Add", vec![Value::string(key), Value::string(value)])
            .unwrap();
        let read = dictionary
            .get_with("Item", vec![Value::string(key)])
            .unwrap();
        assert_eq!(read.text().unwrap(), value);
    }
    dictionary
        .call("Add", vec![Value::string("n"), Value::integer(42)])
        .unwrap();
    let number = dictionary
        .get_with("Item", vec![Value::string("n")])
        .unwrap();
    assert_eq!(number.count().unwrap(), 42);
    let exists = dictionary.call("Exists", vec![Value::string("n")]).unwrap();
    assert!(exists.truth().unwrap());
    assert_eq!(dictionary.get("Count").unwrap().count().unwrap(), 3);
}

#[test]
fn a_property_is_written_and_an_unknown_member_is_refused() {
    let _apartment = Apartment::init("Dictionary").unwrap();
    let dictionary = dictionary();
    dictionary.put("CompareMode", Value::integer(1)).unwrap();
    assert_eq!(dictionary.get("CompareMode").unwrap().count().unwrap(), 1);
    assert!(dictionary.get("Nope").is_err());
}
