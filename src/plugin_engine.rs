/// plugin_engine.rs — Forge CLI v3.0 (Nexus) WASM plugin runtime.
///
/// Loads and executes `.wasm` modules via the Wasmtime engine.
/// Plugins must export a `run() -> i32` function.
use anyhow::Result;
use colored::Colorize;
use tracing::{debug, info};
use wasmtime::{Engine, Linker, Module, Store};

use crate::error::ForgeError;

/// Thin wrapper around the Wasmtime engine for plugin execution.
pub struct PluginEngine {
    engine: Engine,
}

impl PluginEngine {
    /// Create a new plugin engine with default Cranelift JIT config.
    pub fn new() -> Result<Self> {
        let engine = Engine::default();
        Ok(Self { engine })
    }

    /// Load a `.wasm` file and invoke its exported `run` function.
    ///
    /// Returns the `i32` exit code from the plugin.
    pub fn load_and_run_plugin(&self, path: &str, args: &[String]) -> Result<i32> {
        info!("Loading WASM module: {}", path);

        let module = Module::from_file(&self.engine, path).map_err(|e| {
            ForgeError::WasmLoad {
                path: path.to_string(),
                detail: e.to_string(),
            }
        })?;

        let mut store = Store::new(&self.engine, ());
        let linker = Linker::new(&self.engine);
        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| ForgeError::WasmLoad {
                path: path.to_string(),
                detail: format!("Instantiation failed: {e}"),
            })?;

        let run_fn = instance
            .get_typed_func::<(), i32>(&mut store, "run")
            .map_err(|_| ForgeError::WasmMissingRunExport)?;

        debug!("Calling exported `run` function (args: {:?})", args);
        println!(
            "  {} Executing plugin…",
            "▶".bright_yellow()
        );

        let exit_code = run_fn
            .call(&mut store, ())
            .map_err(|e| ForgeError::WasmLoad {
                path: path.to_string(),
                detail: format!("Runtime error: {e}"),
            })?;

        info!("Plugin exited with code {}", exit_code);
        Ok(exit_code)
    }
}
