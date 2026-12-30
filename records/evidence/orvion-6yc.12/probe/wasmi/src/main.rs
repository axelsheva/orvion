//! Пробная сборка: есть ли вызовы wasmi 2.0.6, на которые ссылается ADR 0010. Контракты Orvion не исполняет.

use wasmi::errors::{LimiterError, MemoryError, TableError};
use wasmi::{Config, Engine, Linker, Module, ResourceLimiter, Store};
use wasmparser::{Validator, WasmFeatures};

#[derive(Default)]
struct Limit {
    node: bool, // признак «узел»: отказ выделения памяти
}

impl ResourceLimiter for Limit {
    fn memory_growing(&mut self, _: usize, _: usize, _: Option<usize>) -> Result<bool, LimiterError> {
        Ok(true)
    }
    fn table_growing(&mut self, _: usize, _: usize, _: Option<usize>) -> Result<bool, LimiterError> {
        Ok(true)
    }
    fn memory_grow_failed(&mut self, _: &MemoryError) -> Result<(), LimiterError> {
        self.node = true;
        Err(LimiterError::ResourceLimiterDeniedAllocation)
    }
    fn table_grow_failed(&mut self, _: &TableError) -> Result<(), LimiterError> {
        self.node = true;
        Err(LimiterError::ResourceLimiterDeniedAllocation)
    }
    fn instances(&self) -> usize {
        1
    }
    fn tables(&self) -> usize {
        1
    }
    fn memories(&self) -> usize {
        1
    }
}

fn main() {
    let empty = b"\0asm\x01\0\0\0";
    Validator::new_with_features(WasmFeatures::WASM1.difference(WasmFeatures::FLOATS))
        .validate_all(empty)
        .expect("проверка образа");
    let mut config = Config::default();
    config.floats(false).allow_start_fn(false);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, &empty[..]).expect("сборка образа");
    let mut store = Store::new(&engine, Limit::default());
    store.limiter(|limit| limit);
    Linker::<Limit>::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .expect("экземпляр");
    println!("узел: {}", store.data().node);
}
