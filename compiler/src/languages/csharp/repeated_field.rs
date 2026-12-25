//! Repeated fields.

use crate::generator::Printer;
use crate::languages::csharp::field::{FieldGenerator, FieldInfo};

pub(crate) struct RepeatedField<'a> {
    pub(crate) info: FieldInfo<'a>,
}

impl FieldGenerator for RepeatedField<'_> {
    fn info(&self) -> &FieldInfo<'_> {
        &self.info
    }

    fn write_members(&self, printer: &mut Printer) {
        printer.print(
            &[],
            r#"private static readonly pb::FieldCodec<$type_name$> _repeated_$name$_codec
    = $codec$;
private readonly pbc::RepeatedField<$type_name$> $name$_ = new pbc::RepeatedField<$type_name$>();
"#,
        );
        let collection = format!("pbc::RepeatedField<{}>", self.info.variable("type_name"));
        self.info.write_collection_property(printer, &collection);
    }

    fn write_cloning(&self, printer: &mut Printer) {
        printer.print(&[], "$name$_ = other.$name$_.Clone();\n");
    }

    fn write_merging(&self, printer: &mut Printer) {
        printer.print(&[], "$name$_.Add(other.$name$_);\n");
    }

    fn write_parsing(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "$name$_.AddEntriesFrom($maybe_ref_input$, _repeated_$name$_codec);\n",
        );
    }

    fn write_serialization(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "$name$_.WriteTo($maybe_ref_output$, _repeated_$name$_codec);\n",
        );
    }

    fn write_size(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "size += $name$_.CalculateSize(_repeated_$name$_codec);\n",
        );
    }

    fn write_equals(&self, printer: &mut Printer) {
        printer.print(&[], "if(!$name$_.Equals(other.$name$_)) return false;\n");
    }

    fn write_hash(&self, printer: &mut Printer) {
        printer.print(&[], "hash ^= $name$_.GetHashCode();\n");
    }
}
