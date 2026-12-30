//! Пробная сборка: есть ли вызовы wasmtime 52.0.1, на которые ссылается ADR 0010. Контракты Orvion не исполняет.

use wasmparser::{Validator, WasmFeatures};
use wasmtime::{Config, Engine, Instance, Module, ResourceLimiter, Result, Store};

#[derive(Default)]
struct Limit {
    node: bool, // признак «узел»: отказ выделения памяти
}

impl ResourceLimiter for Limit {
    fn memory_growing(&mut self, _: usize, _: usize, _: Option<usize>) -> Result<bool> {
        Ok(true)
    }
    fn table_growing(&mut self, _: usize, _: usize, _: Option<usize>) -> Result<bool> {
        Ok(true)
    }
    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> Result<()> {
        self.node = true;
        Err(error)
    }
}

fn main() {
    let empty = b"\0asm\x01\0\0\0";
    Validator::new_with_features(WasmFeatures::WASM1.difference(WasmFeatures::FLOATS))
        .validate_all(empty)
        .expect("проверка образа");
    let mut config = Config::new();
    config.wasm_features(WasmFeatures::FLOATS, false);
    let engine = Engine::new(&config).expect("движок");
    let module = Module::new(&engine, &empty[..]).expect("сборка образа");
    let mut store = Store::new(&engine, Limit::default());
    store.limiter(|limit| limit);
    Instance::new(&mut store, &module, &[]).expect("экземпляр");
    println!("узел: {}", store.data().node);
}
