//! Annotations that depend on whether the DSL is only for the JVM.

use protoc_rs_generator::Printer;
use protoc_rs_java_generator::context::Context;
use protoc_rs_java_generator::template::Template;

/// Whether the code may use what only the JVM has. The full runtime does not
/// exist for other platforms.
pub fn is_for_jvm(cx: &Context) -> bool {
    !cx.options.enforce_lite || !cx.options.is_multiplatform_dsl
}

/// The annotation that hides a method from Java, or nothing.
pub fn jvm_synthetic(is_for_jvm: bool) -> &'static str {
    if is_for_jvm {
        "@kotlin.jvm.JvmSynthetic\n"
    } else {
        ""
    }
}

/// Writes the annotation for the name of a method in Java.
pub fn write_jvm_name(cx: &Context, name: &str, p: &mut Printer) {
    if is_for_jvm(cx) {
        p.write_with(
            &[("jvm_name", name)],
            "@kotlin.jvm.JvmName(\"$jvm_name$\")\n",
        );
    }
}
