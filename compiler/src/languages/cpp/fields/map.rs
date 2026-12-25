//! Maps.

use crate::analyzer::pool::{FieldId, MessageId, ValueKind};
use crate::generator::{call, sub, Printer};
use crate::schema::FieldType;

use super::{Base, FieldCode};
use crate::languages::cpp::field_traits::{declared_type, primitive_type};
use crate::languages::cpp::utf8_check::write_utf8_check;
use crate::languages::cpp::variable::{variable, Variable};

pub struct Map<'c> {
    base: Base<'c>,
    entry: MessageId,
    key: FieldId,
    value: FieldId,
    has_required: bool,
    is_lite: bool,
}

fn wire_type(field_type: FieldType) -> String {
    format!("TYPE_{}", declared_type(field_type).to_ascii_uppercase())
}

impl<'c> Map<'c> {
    pub fn new(base: Base<'c>) -> Self {
        let context = base.context;
        let entry = base.node().message_type;
        let entry = entry.unwrap_or_else(|| unreachable!("map fields are messages"));
        let fields = &context.pool[entry].fields;
        Self {
            base,
            entry,
            key: fields[0],
            value: fields[1],
            has_required: context.has_required_fields(entry),
            is_lite: context.is_lite(base.node().file),
        }
    }

    fn write_entry_functions(&self, p: &mut Printer) {
        let pool = self.base.context.pool;
        p.emit(
            vec![
                sub("key_wire_type", wire_type(pool[self.key].kind())),
                sub("val_wire_type", wire_type(pool[self.value].kind())),
            ],
            r#"_pbi::MapEntryFuncs<$Key$, $Val$,
                               _pbi::WireFormatLite::$key_wire_type$,
                               _pbi::WireFormatLite::$val_wire_type$>"#,
        );
    }

    fn write_utf8_checks(&self, p: &mut Printer) {
        for (field, part) in [(self.key, "first"), (self.value, "second")] {
            let arguments =
                format!("entry.{part}.data(), static_cast<int>(entry.{part}.length()),\n");
            write_utf8_check(p, self.base.context, field, &arguments);
        }
    }
}

impl FieldCode for Map<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn variables(&self) -> Vec<Variable> {
        let context = self.base.context;
        let key = primitive_type(context.pool[self.key].value_kind());
        let value = &context.pool[self.value];
        let value_type = match value.value_kind() {
            ValueKind::Message => value
                .message_type
                .map(|id| context.qualified_class_name(id)),
            ValueKind::Enum => value.enum_type.map(|id| context.qualified_enum_name(id)),
            kind => Some(primitive_type(kind).to_string()),
        };
        let value_type = value_type.unwrap_or_default();
        let map = format!("::google::protobuf::Map<{key}, {value_type}>");
        vec![
            variable("Map", map),
            variable("Key", key),
            variable("Val", value_type),
        ]
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$.Clear();
            "#,
        );
    }

    fn clear_message(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$.Clear();
            "#,
        );
    }

    fn merge(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$.MergeFrom($from_field$);
            "#,
        );
    }

    fn swap(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$.InternalSwap(&other->$field_$);
            "#,
        );
    }

    fn copy_construct(&self, p: &mut Printer) {
        self.merge(p);
    }

    fn is_initialized(&self, p: &mut Printer) {
        if self.has_required {
            p.emit(
                vec![],
                r#"
                if (!$pbi$::AllAreInitialized($this_field$)) {
                  return false;
                }
                "#,
            );
        }
    }

    fn needs_is_initialized(&self) -> bool {
        self.has_required
    }

    fn private_members(&self, p: &mut Printer) {
        if self.is_lite {
            p.emit(
                vec![],
                r#"
                $pbi$::MapFieldLite<$Key$, $Val$> $name$_;
                "#,
            );
        } else {
            let globals = self.base.context.globals_name(self.entry);
            p.emit(
                vec![sub("globals", globals)],
                r#"
                $pbi$::MapField<&$globals$, $Key$, $Val$> $name$_;
                "#,
            );
        }
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            [[nodiscard]] $DEPRECATED$ const $Map$& $name$() const;
            [[nodiscard]] $DEPRECATED$ $Map$* $nonnull$ $mutable_name$();
            "#,
        );
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            const $Map$& $_internal_name$() const;
            $Map$* $nonnull$ $_internal_mutable_name$();
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline const $Map$& $Msg$::_internal_$name$() const {
              $pbi$::TSanRead(&_impl_);
              return $field_$.GetMap();
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline const $Map$& $Msg$::$name$() const ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_get$;
              // @@protoc_insertion_point(field_map:$pkg.Msg.field$)
              return _internal_$name$();
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Map$* $nonnull$ $Msg$::_internal_mutable_$name$() {
              $pbi$::TSanWrite(&_impl_);
              return $field_$.MutableMap();
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Map$* $nonnull$ $Msg$::mutable_$name$()
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $set_hasbit$;
              $annotate_mutable$;
              // @@protoc_insertion_point(field_mutable_map:$pkg.Msg.field$)
              return _internal_mutable_$name$();
            }
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        let key = self.base.context.pool[self.key].kind();
        let sorter = if key == FieldType::String {
            "MapSorterPtr"
        } else {
            "MapSorterFlat"
        };
        let write_functions = |p: &mut Printer| {
            self.write_entry_functions(p);
            p.emit(vec![], ";");
        };
        p.emit(
            vec![
                sub("Sorter", sorter),
                call("CheckUtf8", |p| self.write_utf8_checks(p)),
                call("Funcs", write_functions),
            ],
            r#"
            if (!this_._internal_$name$().empty()) {
              using MapType = $Map$;
              using WireHelper = $Funcs$;
              const auto& field = this_._internal_$name$();

              if (stream->IsSerializationDeterministic() && field.size() > 1) {
                for (const auto& entry : $pbi$::$Sorter$<MapType>(field)) {
                  target = WireHelper::InternalSerialize(
                      $number$, entry.first, entry.second, target, stream);
                  $CheckUtf8$;
                }
              } else {
                for (const auto& entry : field) {
                  target = WireHelper::InternalSerialize(
                      $number$, entry.first, entry.second, target, stream);
                  $CheckUtf8$;
                }
              }
            }
            "#,
        );
    }

    fn byte_size(&self, p: &mut Printer) {
        p.emit(
            vec![call("Funcs", |p| self.write_entry_functions(p))],
            r#"
            total_size +=
                $kTagBytes$ * $pbi$::FromIntSize(this_._internal_$name$_size());
            for (const auto& entry : this_._internal_$name$()) {
              total_size += $Funcs$::ByteSizeLong(entry.first, entry.second);
            }
            "#,
        );
    }
}
