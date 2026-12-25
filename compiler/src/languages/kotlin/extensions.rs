//! Access to the extensions of a message in the DSL.

use crate::generator::Printer;
use crate::languages::java::context::Context;
use crate::languages::java::template::Template;

use crate::languages::kotlin::dsl::{is_for_jvm, write_jvm_name};

/// Writes all functions for a message with extension ranges.
pub fn write(cx: &Context, p: &mut Printer) {
    p.write(r#"
        @Suppress("UNCHECKED_CAST")
        $jvm_synthetic$public operator fun <T : kotlin.Any> get(extension: com.google.protobuf.ExtensionLite<$message$, T>): T {
          return if (extension.isRepeated) {
            get(extension as com.google.protobuf.ExtensionLite<$message$, kotlin.collections.List<*>>) as T
          } else {
            _builder.getExtension(extension)
          }
        }

    "#);
    if is_for_jvm(cx) {
        p.write("$jvm_synthetic$");
        p.write(
            "@kotlin.OptIn(com.google.protobuf.kotlin.OnlyForUseByGeneratedProtoCode::class)\n",
        );
        write_jvm_name(cx, "-getRepeatedExtension", p);
        p.write(r"
        public operator fun <E : kotlin.Any> get(
          extension: com.google.protobuf.ExtensionLite<$message$, kotlin.collections.List<E>>
        ): com.google.protobuf.kotlin.ExtensionList<E, $message$> {
          return com.google.protobuf.kotlin.ExtensionList(extension, _builder.getExtension(extension))
        }

    ");
    }
    p.write(r#"
        $jvm_synthetic$public operator fun contains(extension: com.google.protobuf.ExtensionLite<$message$, *>): kotlin.Boolean {
          return _builder.hasExtension(extension)
        }

        $jvm_synthetic$public fun clear(extension: com.google.protobuf.ExtensionLite<$message$, *>) {
          _builder.clearExtension(extension)
        }

        $jvm_synthetic$public fun <T : kotlin.Any> setExtension(extension: com.google.protobuf.ExtensionLite<$message$, T>, value: T) {
          _builder.setExtension(extension, value)
        }

        $jvm_synthetic$@Suppress("NOTHING_TO_INLINE")
        public inline operator fun <T : kotlin.Comparable<T>> set(
          extension: com.google.protobuf.ExtensionLite<$message$, T>,
          value: T
        ) {
          setExtension(extension, value)
        }

        $jvm_synthetic$@Suppress("NOTHING_TO_INLINE")
        public inline operator fun set(
          extension: com.google.protobuf.ExtensionLite<$message$, com.google.protobuf.ByteString>,
          value: com.google.protobuf.ByteString
        ) {
          setExtension(extension, value)
        }

        $jvm_synthetic$@Suppress("NOTHING_TO_INLINE")
        public inline operator fun <T : com.google.protobuf.MessageLite> set(
          extension: com.google.protobuf.ExtensionLite<$message$, T>,
          value: T
        ) {
          setExtension(extension, value)
        }

    "#);
    if is_for_jvm(cx) {
        write_list_functions(p);
    }
}

fn write_list_functions(p: &mut Printer) {
    p.write(r#"
        $jvm_synthetic$public fun <E : kotlin.Any> com.google.protobuf.kotlin.ExtensionList<E, $message$>.add(value: E) {
          _builder.addExtension(this.extension, value)
        }

        $jvm_synthetic$@Suppress("NOTHING_TO_INLINE")
        public inline operator fun <E : kotlin.Any> com.google.protobuf.kotlin.ExtensionList<E, $message$>.plusAssign(value: E) {
          add(value)
        }

        $jvm_synthetic$public fun <E : kotlin.Any> com.google.protobuf.kotlin.ExtensionList<E, $message$>.addAll(values: kotlin.collections.Iterable<E>) {
          for (value in values) {
            add(value)
          }
        }

        $jvm_synthetic$@Suppress("NOTHING_TO_INLINE")
        public inline operator fun <E : kotlin.Any> com.google.protobuf.kotlin.ExtensionList<E, $message$>.plusAssign(values: kotlin.collections.Iterable<E>) {
          addAll(values)
        }

        $jvm_synthetic$public operator fun <E : kotlin.Any> com.google.protobuf.kotlin.ExtensionList<E, $message$>.set(index: Int, value: E) {
          _builder.setExtension(this.extension, index, value)
        }

        $jvm_synthetic$@Suppress("NOTHING_TO_INLINE")
        public inline fun com.google.protobuf.kotlin.ExtensionList<*, $message$>.clear() {
          clear(extension)
        }

    "#);
}
