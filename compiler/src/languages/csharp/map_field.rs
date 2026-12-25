//! Map fields.

use crate::generator::Printer;
use crate::languages::csharp::field::{map_entry_types, FieldGenerator, FieldInfo};

pub(crate) struct MapField<'a> {
    info: FieldInfo<'a>,
    /// Type and codec.
    key: (String, String),
    value: (String, String),
}

impl<'a> MapField<'a> {
    pub(crate) fn new(info: FieldInfo<'a>) -> Self {
        let (key, value) = (map_entry_types(&info, 0), map_entry_types(&info, 1));
        Self { info, key, value }
    }
}

impl FieldGenerator for MapField<'_> {
    fn info(&self) -> &FieldInfo<'_> {
        &self.info
    }

    fn write_members(&self, printer: &mut Printer) {
        let collection = format!("pbc::MapField<{}, {}>", self.key.0, self.value.0);
        let variables = [
            ("collection_type", collection.as_str()),
            ("key_codec", &self.key.1),
            ("value_codec", &self.value.1),
        ];
        printer.print(
            &variables,
            r#"private static readonly $collection_type$.Codec _map_$name$_codec
    = new $collection_type$.Codec($key_codec$, $value_codec$, $tag$);
private readonly $collection_type$ $name$_ = new $collection_type$();
"#,
        );
        self.info.write_collection_property(printer, &collection);
    }

    fn write_cloning(&self, printer: &mut Printer) {
        printer.print(&[], "$name$_ = other.$name$_.Clone();\n");
    }

    fn write_merging(&self, printer: &mut Printer) {
        printer.print(&[], "$name$_.MergeFrom(other.$name$_);\n");
    }

    fn write_parsing(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "$name$_.AddEntriesFrom($maybe_ref_input$, _map_$name$_codec);\n",
        );
    }

    fn write_serialization(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "$name$_.WriteTo($maybe_ref_output$, _map_$name$_codec);\n",
        );
    }

    fn write_size(&self, printer: &mut Printer) {
        printer.print(&[], "size += $name$_.CalculateSize(_map_$name$_codec);\n");
    }

    fn write_equals(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "if (!$property_name$.Equals(other.$property_name$)) return false;\n",
        );
    }

    fn write_hash(&self, printer: &mut Printer) {
        printer.print(&[], "hash ^= $property_name$.GetHashCode();\n");
    }
}
