//! Lists and maps in the DSL.

use crate::generator::{sub, Printer};
use crate::languages::java::doc_comment::Accessor;
use crate::languages::java::java_type::JavaType;
use crate::languages::java::template::Template;

use crate::languages::kotlin::field::FieldGenerator;

fn write_proxy(p: &mut Printer) {
    p.write(
        r"
            /**
             * An uninstantiable, behaviorless type to represent the field in
             * generics.
             */
            @kotlin.OptIn(com.google.protobuf.kotlin.OnlyForUseByGeneratedProtoCode::class)
            public class $kt_capitalized_name$Proxy private constructor() : com.google.protobuf.kotlin.DslProxy()
        ",
    );
}

/// A function for a list.
struct ListFunction {
    accessor: Accessor,
    /// First part of its name in Java.
    jvm_verb: &'static str,
    is_inline_operator: bool,
    template: &'static str,
}

const LIST_FUNCTIONS: [ListFunction; 6] = [
    ListFunction {
        accessor: Accessor::ListAdder,
        jvm_verb: "add",
        is_inline_operator: false,
        template: "public fun $list$.add(value: $kt_type$) {\n  \
                   _builder.add$capitalized_name$(value)\n}",
    },
    ListFunction {
        accessor: Accessor::ListAdder,
        jvm_verb: "plusAssign",
        is_inline_operator: true,
        template: "public inline operator fun $list$.plusAssign(value: $kt_type$) {\n  \
                   add(value)\n}",
    },
    ListFunction {
        accessor: Accessor::ListMultiAdder,
        jvm_verb: "addAll",
        is_inline_operator: false,
        template: "public fun $list$.addAll(values: kotlin.collections.Iterable<$kt_type$>) {\n  \
                   _builder.addAll$capitalized_name$(values)\n}",
    },
    ListFunction {
        accessor: Accessor::ListMultiAdder,
        jvm_verb: "plusAssignAll",
        is_inline_operator: true,
        template: "public inline operator fun $list$.plusAssign(values: \
                   kotlin.collections.Iterable<$kt_type$>) {\n  addAll(values)\n}",
    },
    ListFunction {
        accessor: Accessor::ListIndexedSetter,
        jvm_verb: "set",
        is_inline_operator: false,
        template: "public operator fun $list$.set(index: kotlin.Int, value: $kt_type$) {\n  \
                   _builder.set$capitalized_name$(index, value)\n}",
    },
    ListFunction {
        accessor: Accessor::Clearer,
        jvm_verb: "clear",
        is_inline_operator: false,
        template: "public fun $list$.clear() {\n  _builder.clear$capitalized_name$()\n}",
    },
];

fn write_list_property(field: &FieldGenerator, p: &mut Printer) {
    if field.info.java_type() == JavaType::String {
        field.write_accessor_doc(Accessor::ListGetter, p);
        p.write(
            "$kt_deprecation$public val $kt_name$: $list$\n\
             @kotlin.OptIn(com.google.protobuf.kotlin.OnlyForUseByGeneratedProtoCode::class)\n",
        );
    } else {
        field.write_doc(p);
        p.write("$kt_deprecation$ public val $kt_name$: $list$\n$  jvm_synthetic$");
    }
    p.write("  get() = com.google.protobuf.kotlin.DslList(\n");
    p.write("    _builder.$kt_property_name$List\n  )\n");
}

/// Writes the property and the functions for a repeated field.
pub fn write_list(field: &FieldGenerator, p: &mut Printer) {
    write_proxy(p);
    let java_type = field.info.java_type();
    let list = format!(
        "com.google.protobuf.kotlin.DslList<{}, {}Proxy>",
        p.variable("kt_type"),
        field.capitalized_name
    );
    p.with_variables(vec![sub("list", list)], |p| {
        write_list_property(field, p);
        for function in &LIST_FUNCTIONS {
            field.write_accessor_doc(function.accessor, p);
            // `protoc` gives the wrong name to the last function for strings.
            let is_clearer = function.accessor == Accessor::Clearer;
            let jvm_verb = if is_clearer && java_type == JavaType::String {
                "set"
            } else {
                function.jvm_verb
            };
            p.write("$jvm_synthetic$");
            field.write_jvm_name(jvm_verb, "", p);
            if function.is_inline_operator {
                p.write("@Suppress(\"NOTHING_TO_INLINE\")\n");
            }
            p.write(function.template);
            // Not all functions are followed by a line break.
            let ends_line = match java_type {
                JavaType::Message => true,
                JavaType::String => !is_clearer && function.accessor != Accessor::ListIndexedSetter,
                _ => false,
            };
            if ends_line {
                p.write("\n");
            }
        }
    });
}

/// A function for a map.
struct MapFunction {
    /// First part of its name in Java.
    jvm_verb: &'static str,
    has_synthetic: bool,
    is_inline_operator: bool,
    template: &'static str,
}

const MAP_FUNCTIONS: [MapFunction; 5] = [
    MapFunction {
        jvm_verb: "put",
        has_synthetic: false,
        is_inline_operator: false,
        template: "public fun $map$\n  .put(key: $kt_key_type$, value: $kt_value_type$) {\n     \
                   _builder.put$capitalized_name$(key, value)\n   }\n",
    },
    MapFunction {
        jvm_verb: "set",
        has_synthetic: true,
        is_inline_operator: true,
        template:
            "public inline operator fun $map$\n  \
                   .set(key: $kt_key_type$, value: $kt_value_type$) {\n     put(key, value)\n   }\n",
    },
    MapFunction {
        jvm_verb: "remove",
        has_synthetic: true,
        is_inline_operator: false,
        template: "public fun $map$\n  .remove(key: $kt_key_type$) {\n     \
                   _builder.remove$capitalized_name$(key)\n   }\n",
    },
    MapFunction {
        jvm_verb: "putAll",
        has_synthetic: true,
        is_inline_operator: false,
        template: "public fun $map$\n  \
                   .putAll(map: kotlin.collections.Map<$kt_key_type$, $kt_value_type$>) {\n     \
                   _builder.putAll$capitalized_name$(map)\n   }\n",
    },
    MapFunction {
        jvm_verb: "clear",
        has_synthetic: true,
        is_inline_operator: false,
        template: "public fun $map$\n  .clear() {\n     \
                   _builder.clear$capitalized_name$()\n   }\n",
    },
];

/// Writes the property and the functions for a map field.
pub fn write_map(field: &FieldGenerator, p: &mut Printer) {
    write_proxy(p);
    let map = format!(
        "com.google.protobuf.kotlin.DslMap<{}, {}, {}Proxy>",
        p.variable("kt_key_type"),
        p.variable("kt_value_type"),
        field.capitalized_name
    );
    p.with_variables(vec![sub("map", map)], |p| {
        field.write_doc(p);
        p.write("$kt_deprecation$ public val $kt_name$: $map$\n$  jvm_synthetic$");
        field.write_jvm_name("get", "Map", p);
        p.write("  get() = com.google.protobuf.kotlin.DslMap(\n");
        p.write("    _builder.$kt_property_name$Map\n  )\n");
        for function in &MAP_FUNCTIONS {
            field.write_doc(p);
            if function.has_synthetic {
                p.write("$jvm_synthetic$");
            }
            field.write_jvm_name(function.jvm_verb, "", p);
            if function.is_inline_operator {
                p.write("@Suppress(\"NOTHING_TO_INLINE\")\n");
            }
            p.write(function.template);
        }
    });
}
