// The program rustc with the back end Cranelift inside. Usually rustc loads its back end from a file, also to print its long version
#![feature(rustc_private)]
use rustc_driver::{Callbacks, RunCompiler};
use rustc_interface::{interface::Config, util};
use rustc_target::spec::PanicStrategy;

struct Settings;

impl Callbacks for Settings {
    fn config(&mut self, config: &mut Config) {
        // Cranelift cannot unwind, so a panic ends the program
        config.opts.cg.panic = Some(PanicStrategy::Abort);
        config.opts.debugging_opts.panic_abort_tests = true;
        // Cranelift does not put functions into each other, so this has to happen before it
        config.opts.debugging_opts.mir_opt_level.get_or_insert(3);
        // The linker of this repository, next to this program. Cranelift makes the name of the assembler from its name: ras
        if let (None, Ok(own)) = (&config.opts.cg.linker, std::env::current_exe()) {
            config.opts.cg.linker = Some(own.with_file_name("rld")).filter(|path| path.exists());
        }
    }
}

fn print_long_version() {
    let known = |text: Option<&'static str>| text.unwrap_or("unknown");
    println!("rustc {}", known(util::version_str()));
    println!("binary: rustc");
    println!("commit-hash: {}", known(util::commit_hash_str()));
    println!("commit-date: {}", known(util::commit_date_str()));
    println!("host: {}", rustc_session::config::host_triple());
    println!("release: {}", known(util::release_str()));
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let has = |names: &[&str]| arguments.iter().any(|a| names.contains(&a.as_str()));
    if has(&["-vV", "-Vv"]) || has(&["-V", "--version"]) && has(&["-v", "--verbose"]) {
        return print_long_version();
    }
    rustc_driver::init_rustc_env_logger();
    std::process::exit(rustc_driver::catch_with_exit_code(|| {
        let mut settings = Settings;
        let mut compiler = RunCompiler::new(&arguments, &mut settings);
        compiler.set_make_codegen_backend(Some(Box::new(|_| rustc_codegen_cranelift::__rustc_codegen_backend())));
        compiler.run()
    }));
}
