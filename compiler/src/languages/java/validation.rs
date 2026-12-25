//! Refuses files for which no valid Java code can be written.

use crate::analyzer::pool::Element;
use crate::languages::java::class_names::any_type_name;
use crate::languages::java::context::Context;
use crate::languages::java::features;

fn has_invalid_character(name: &str) -> bool {
    name.contains([';', '\r', '\n', ' '])
}

/// Checks the file of the context. The warnings of `protoc` are left out,
/// because it does not print them.
pub fn check(cx: &Context) -> Result<(), String> {
    let file = &cx.pool[cx.file];
    let mut errors = String::new();
    let package = cx.classes.package(cx.file);
    let class = cx.classes.file_class(cx.file);
    for (kind, name) in [("java_package", package), ("classname", &class)] {
        if has_invalid_character(name) {
            errors.push_str(&format!(
                "{}: {kind} contains invalid characters ({name})\n",
                file.name
            ));
        }
    }
    if any_type_name(cx.pool, cx.file, |name| name == class) {
        return Err(format!(
            "{}: Cannot generate Java output because the file's outer class name, \"{class}\", \
             matches the name of one of the types declared inside it.  Please either rename the \
             type or use the java_outer_classname option to specify a different outer class name \
             for the .proto file.",
            file.name
        ));
    }
    let elements = cx.pool.elements(cx.file);
    check_enum_names(cx, &elements, &mut errors);
    check_closed_enums(cx, &elements, &mut errors);
    check_java_features(cx, &elements, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_enum_names(cx: &Context, elements: &[Element], errors: &mut String) {
    for element in elements {
        let Element::Enum(id) = element else {
            continue;
        };
        let node = &cx.pool[*id];
        let parent = node.containing_type.map(|id| &cx.pool[id].name);
        if parent == Some(&node.name) {
            errors.push_str(&format!(
                "{}: Cannot generate Java output because the enum \"{}\" would be an enum nested \
                 inside a class with the same name, which is not allowed in the Java language. \
                 Please rename either the enum or containing message name.\n",
                cx.pool[cx.file].name, node.full_name
            ));
        }
    }
}

/// Fields without presence start with a number the enum may not have.
fn check_closed_enums(cx: &Context, elements: &[Element], errors: &mut String) {
    for element in elements {
        let Element::Field(id) = element else {
            continue;
        };
        let field = &cx.pool[*id];
        if field.enum_type.is_some()
            && !features::supports_unknown_enum_values(cx.pool, *id)
            && !field.has_presence()
            && !field.is_repeated()
        {
            errors.push_str(&format!(
                "Field {} has a closed enum type with implicit presence.\n",
                field.full_name
            ));
        }
    }
}

fn check_java_features(cx: &Context, elements: &[Element], errors: &mut String) {
    let is_enum = |element: &&Element| matches!(element, Element::Enum(_));
    for element in elements.iter().filter(is_enum) {
        if let Element::Enum(id) = element {
            let node = &cx.pool[*id];
            if features::is_large_enum(cx.pool, *id) && node.is_closed() {
                errors.push_str(&format!(
                    "{} is a closed enum and can not be used with the large_enum feature.  Please \
                     migrate to an open enum first, which is a better fit for extremely large \
                     enums.\n",
                    node.full_name
                ));
            }
        }
        if let Err(error) = features::check_nesting_feature(cx.pool, *element) {
            errors.push_str(&error);
        }
    }
    for element in elements.iter().filter(|element| !is_enum(element)) {
        if let Err(error) = features::check_nesting_feature(cx.pool, *element) {
            errors.push_str(&error);
        }
    }
}
