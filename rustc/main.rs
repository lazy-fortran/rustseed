// The program rustc with the back end Cranelift inside. Usually rustc loads its back end from a file
#![feature(rustc_private)]
extern crate stop as _;
use rustc_driver::Callbacks;
use rustc_interface::interface::Config;
use rustc_session::EarlyDiagCtxt;
use rustc_session::config::ErrorOutputType;
use rustc_target::spec::PanicStrategy;

struct Settings;

impl Callbacks for Settings {
    fn config(&mut self, config: &mut Config) {
        // A panic ends the program, as in the library that R3 translates
        config.opts.cg.panic = Some(PanicStrategy::Abort);
        config.opts.unstable_opts.panic_abort_tests = true;
        // The linker of this repository, next to this program
        if let (None, Ok(own)) = (&config.opts.cg.linker, std::env::current_exe()) {
            config.opts.cg.linker = Some(own.with_file_name("rld")).filter(|path| path.exists());
        }
        config.make_codegen_backend = Some(Box::new(|_| rustc_codegen_cranelift::__rustc_codegen_backend()));
    }
}

fn main() -> std::process::ExitCode {
    rustc_driver::init_rustc_env_logger(&EarlyDiagCtxt::new(ErrorOutputType::default()));
    let arguments: Vec<String> = std::env::args().collect();
    rustc_driver::catch_with_exit_code(|| rustc_driver::run_compiler(&arguments, &mut Settings))
}
