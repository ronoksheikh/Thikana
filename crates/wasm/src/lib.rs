//! Single-isolate WebAssembly bindings around the shared native inference core.
use std::cell::RefCell;
use thikana_core::{Scratch, Thikana};
use wasm_bindgen::prelude::*;

thread_local! {
    static MODEL: RefCell<Option<Thikana>> = const { RefCell::new(None) };
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());
}

/// Initialize once with bytes supplied by the caller. No filesystem or network access.
#[wasm_bindgen(js_name = initModel)]
pub fn init_model(bytes: &[u8]) -> Result<(), JsValue> {
    let model = Thikana::from_bytes(bytes).map_err(|e| JsValue::from_str(&e.to_string()))?;
    MODEL.with(|slot| *slot.borrow_mut() = Some(model));
    Ok(())
}

/// Return the metadata of the model loaded in this isolate.
#[wasm_bindgen(js_name = modelInfo)]
pub fn model_info() -> Result<JsValue, JsValue> {
    MODEL.with(|slot| {
        let model = slot.borrow();
        let model = model
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Call initModel with model bytes first"))?;
        let json = serde_json::to_string(model.model_info())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        js_sys::JSON::parse(&json)
    })
}

/// Return the same prediction fields as the native library and HTTP API.
#[wasm_bindgen(js_name = detectCity)]
pub fn detect_city(address: &str) -> Result<JsValue, JsValue> {
    MODEL.with(|slot| {
        let model = slot.borrow();
        let model = model
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Call initModel with model bytes first"))?;
        SCRATCH.with(|scratch| {
            let prediction = model
                .predict_with_scratch(address, &mut scratch.borrow_mut())
                .map_err(|e| JsValue::from_str(&e.to_string()))?;
            let json = serde_json::to_string(&prediction)
                .map_err(|e| JsValue::from_str(&e.to_string()))?;
            js_sys::JSON::parse(&json)
        })
    })
}
