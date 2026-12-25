//! Writes the parse tables of messages.

use crate::analyzer::pool::{FieldId, MessageId, ValueKind};
use crate::generator::{call, sub, Printer};
use crate::schema::OptimizeMode;

use crate::languages::cpp::context::Context;
use crate::languages::cpp::field_layout::FieldLayout;
use crate::languages::cpp::parse_table::{Aux, FastEntry, FieldEntry, ParseTable};

/// Hasbit in the entry of a field that has none.
const NO_HASBIT: usize = 63;

/// Writes the parse table of one message. The templates use the variables of
/// the message.
pub struct ParseTableWriter<'c> {
    context: &'c Context<'c>,
    message: MessageId,
    has_hasbits: bool,
    table: ParseTable,
}

impl<'c> ParseTableWriter<'c> {
    pub fn new(context: &'c Context<'c>, message: MessageId, layout: &FieldLayout) -> Self {
        let fields = context.fields_by_number(message);
        Self {
            context,
            message,
            has_hasbits: layout.has_hasbits(),
            table: context.parse_table(message, &fields, |field| layout.hasbit(field)),
        }
    }

    fn size_log2(&self) -> u32 {
        self.table.fast.len().ilog2()
    }

    fn write_comment(&self, p: &mut Printer, field: FieldId) {
        p.format("// $1$\n", &[&self.context.field_comment(field)]);
    }

    pub fn write_type(&self, p: &mut Printer) {
        let names = self.table.names.iter().map(Vec::len).sum::<usize>();
        let blocks = self.table.skip_blocks.iter();
        let lookup_size = 2 + blocks.map(|b| 3 + 2 * b.entries.len()).sum::<usize>();
        p.emit(
            vec![
                sub("table_size_log2", self.size_log2()),
                sub("num_field_entries", self.table.fields.len()),
                sub("num_field_aux", self.table.aux.len()),
                // One more for the end of the literal.
                sub("name_table_size", if names == 0 { 0 } else { names + 1 }),
                sub("field_lookup_size", lookup_size),
            ],
            r#"
            using ParseTableT_ =
                $pbi$::TcParseTable<$table_size_log2$, $num_field_entries$,
                                    $num_field_aux$, $name_table_size$,
                                    $field_lookup_size$>;
            "#,
        );
    }

    pub fn write_table(&self, p: &mut Printer) {
        p.emit(
            vec![
                call("table_base", |p| self.write_base(p)),
                call("fast_entries", |p| self.write_fast_entries(p)),
                call("field_lookup_table", |p| self.write_lookup_table(p)),
                call("field_and_aux_entries", |p| self.write_entries(p)),
                call("field_names", |p| self.write_names(p)),
            ],
            r#"
            constexpr $Msg$::ParseTableT_ $Msg$::_Internal::GenerateParseTable(const ::_pbi::ClassData* class_data) {
              return ParseTableT_{
                {
                  $table_base$
                }, {{
                  $fast_entries$
                }}, {{
                  $field_lookup_table$
                }}, $field_and_aux_entries$,
                {{
                  $field_names$,
                }},
              };
            }
            "#,
        );
    }

    fn write_base(&self, p: &mut Printer) {
        let node = &self.context.pool[self.message];
        let has_hasbits = self.has_hasbits || self.context.pool.is_map_entry(self.message);
        let extensions = if node.extension_ranges.is_empty() {
            "0, // no _extensions_\n"
        } else {
            "PROTOBUF_FIELD_OFFSET($Msg$, $extensions$),\n"
        };
        let fields = if self.table.fields.is_empty() {
            "field_names),  // no field_entries"
        } else {
            "field_entries),"
        };
        let aux = if self.table.aux.is_empty() {
            "field_names),  // no aux_entries"
        } else {
            "aux_entries),"
        };
        let post_loop_handler = if self.context.needs_post_loop_handler(self.message) {
            "&$Msg$::PostLoopHandler,\n"
        } else {
            "nullptr,  // post_loop_handler\n"
        };
        let last = self.table.fields.last();
        let last_number = last.map_or(0, |entry| self.context.pool[entry.id].number);
        p.emit(
            vec![
                call("has_bits_offset", |p| {
                    if has_hasbits {
                        p.emit(vec![], "PROTOBUF_FIELD_OFFSET($Msg$, _impl_._has_bits_),\n");
                    } else {
                        p.emit(
                            vec![],
                            r#"
                            PROTOBUF_FIELD_OFFSET($Msg$,
                                                  _impl_._cached_size_),  // no hasbits
                            "#,
                        );
                    }
                }),
                call("extension_offset", |p| {
                    p.emit(vec![], extensions);
                }),
                sub("fields", fields),
                sub("aux", aux),
                call("post_loop_handler", |p| {
                    p.emit(vec![], post_loop_handler);
                }),
                sub("max_field_number", last_number),
                sub("fast_idx_mask", ((1 << self.size_log2()) - 1) << 3),
                sub("skipmap32", self.table.skip_map),
                sub("num_field_entries", self.table.fields.len()),
                sub("num_aux_entries", self.table.aux.len()),
                sub("fallback", self.table.fallback),
            ],
            r#"
            $has_bits_offset$,
            $extension_offset$,
            $max_field_number$, $fast_idx_mask$,  // max_field_number, fast_idx_mask
            offsetof(ParseTableT_, field_lookup_table),
            $skipmap32$,  // skipmap
            offsetof(ParseTableT_, $fields$
            $num_field_entries$,  // num_field_entries
            $num_aux_entries$,  // num_aux_entries
            offsetof(ParseTableT_, $aux$
            class_data,
            $post_loop_handler$,
            ::_pbi::TcParser::$fallback$,  // fallback
            "#,
        );
    }

    fn write_fast_entries(&self, p: &mut Printer) {
        for entry in &self.table.fast {
            match entry {
                FastEntry::Empty => {
                    p.emit(
                        vec![],
                        r#"
                        {::_pbi::TcParser::MiniParse, {}},
                        "#,
                    );
                }
                FastEntry::Mini {
                    index,
                    function,
                    coded_tag,
                } => {
                    let field = &self.table.fields[*index];
                    self.write_comment(p, field.id);
                    p.emit(
                        vec![
                            sub("target", format!("::_pbi::TcParser::{function}")),
                            sub("coded_tag", coded_tag),
                            sub("function_index", field.kind),
                            sub("index", index),
                        ],
                        r#"
                        {$target$,
                         {$coded_tag$, ::uint8_t{$function_index$},
                          ::uint32_t{
                              PROTOBUF_FIELD_OFFSET(ParseTableT_, field_entries) +
                              sizeof(_pbi::TcParseTableBase::FieldEntry) * $index$}}},
                        "#,
                    );
                }
                FastEntry::Field {
                    index,
                    function,
                    coded_tag,
                    aux,
                } => {
                    let field = &self.table.fields[*index];
                    self.write_comment(p, field.id);
                    p.emit(
                        vec![
                            sub("target", self.fast_function(field, function)),
                            sub("coded_tag", coded_tag),
                            sub("hasbit_idx", field.hasbit.unwrap_or(NO_HASBIT)),
                            sub("aux_idx", aux),
                            sub("field_name", self.context.field_member(field.id)),
                        ],
                        r#"
                        {$target$,
                         {$coded_tag$, $hasbit_idx$, $aux_idx$,
                          PROTOBUF_FIELD_OFFSET($Msg$, $field_name$)}},
                        "#,
                    );
                }
                FastEntry::Other {
                    function,
                    coded_tag,
                    tag,
                } => {
                    p.emit(
                        vec![
                            sub("target", format!("::_pbi::TcParser::{function}")),
                            sub("coded_tag", coded_tag),
                            sub("nonfield_info", tag),
                        ],
                        r#"
                        {$target$, {$coded_tag$, ::uint16_t{$nonfield_info$}}},
                        "#,
                    );
                }
            }
        }
    }

    /// Integers with a one byte tag have faster functions, which know where
    /// the member is.
    fn fast_function(&self, field: &FieldEntry, function: &str) -> String {
        let node = &self.context.pool[field.id];
        let integer_type = match function {
            "FastV8S1" => "bool",
            "FastV32S1" => "::uint32_t",
            "FastV64S1" => "::uint64_t",
            _ => return format!("::_pbi::TcParser::{function}"),
        };
        if self.context.optimize_mode(node.file) != OptimizeMode::Speed {
            return format!("::_pbi::TcParser::{function}");
        }
        let class = self.context.class_name(self.message);
        let member = self.context.field_member(field.id);
        let hasbit = field.hasbit.unwrap_or(NO_HASBIT);
        format!(
            "::_pbi::TcParser::SingularVarintNoZag1<{integer_type}, \
             offsetof({class}, {member}), {hasbit}>()"
        )
    }

    fn write_lookup_table(&self, p: &mut Printer) {
        for block in &self.table.skip_blocks {
            p.emit(
                vec![
                    sub("lower", block.first_number & 0xFFFF),
                    sub("upper", block.first_number >> 16),
                    sub("size", block.entries.len()),
                ],
                "$lower$, $upper$, $size$,\n",
            );
            for (skip_map, index) in &block.entries {
                p.emit(
                    vec![sub("skipmap", skip_map), sub("offset", index)],
                    r#"
                    $skipmap$, $offset$,
                    "#,
                );
            }
        }
        p.emit(vec![], "65535, 65535\n");
    }

    fn write_entries(&self, p: &mut Printer) {
        if self.table.fields.is_empty() && self.table.aux.is_empty() {
            p.emit(vec![], "// no field_entries, or aux_entries\n");
            return;
        }
        let write_aux = |p: &mut Printer| {
            if self.table.aux.is_empty() {
                p.emit(vec![], "// no aux_entries\n");
            } else {
                p.emit(
                    vec![call("aux_entries_list", |p| self.write_aux_entries(p))],
                    r#"
                    {{
                        $aux_entries_list$
                    }},
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("field_entries", |p| self.write_field_entries(p)),
                call("aux_entries", write_aux),
            ],
            r#"
            {{
              $field_entries$,
            }},
            $aux_entries$"#,
        );
    }

    fn write_field_entries(&self, p: &mut Printer) {
        for entry in &self.table.fields {
            self.write_comment(p, entry.id);
            let oneof = self.context.real_oneof(entry.id);
            let hasbit = match (oneof, entry.hasbit) {
                (Some(oneof), _) => {
                    let index = self.context.pool[oneof].index;
                    format!("_Internal::kOneofCaseOffset + {}", 4 * index)
                }
                (None, Some(index)) => format!("_Internal::kHasBitsOffset + {index}"),
                (None, None) => "-1".to_string(),
            };
            p.emit(
                vec![
                    sub("member", self.context.field_member(entry.id)),
                    sub("has_idx", hasbit),
                    sub("aux_idx", entry.aux),
                    sub("type_card", &entry.type_card),
                ],
                r#"
                {PROTOBUF_FIELD_OFFSET($Msg$, $member$), $has_idx$, $aux_idx$, (0 | $type_card$)},
                "#,
            );
        }
    }

    fn write_aux_entries(&self, p: &mut Printer) {
        for aux in &self.table.aux {
            match aux {
                Aux::Nothing => p.emit(vec![], "{},\n"),
                Aux::Message(id) => {
                    p.emit(
                        vec![sub("sub_globals", self.context.qualified_globals_name(*id))],
                        r#"
                        {::_pbi::FieldAuxClassData(), &$sub_globals$},
                        "#,
                    );
                }
                Aux::WeakMessage(id) => {
                    let name = self.context.qualified_globals_name(*id);
                    p.emit(vec![sub("name", name)], "{&$name$ptr_},\n");
                }
                Aux::EnumRange(first, last) => {
                    p.emit(
                        vec![sub("first", first), sub("last", last)],
                        "{$first$, $last$},\n",
                    );
                }
                Aux::Enum(id) => {
                    p.emit(
                        vec![sub("name", self.context.qualified_enum_name(*id))],
                        "{::_pbi::FieldAuxEnumData{}, $name$_internal_data_},\n",
                    );
                }
                Aux::Map(field) => self.write_map_aux(p, *field),
            }
        }
    }

    fn write_map_aux(&self, p: &mut Printer, field: FieldId) {
        let context = self.context;
        let node = &context.pool[field];
        let Some(entry) = node.message_type else {
            return;
        };
        let fields = &context.pool[entry].fields;
        let (key, value) = (&context.pool[fields[0]], &context.pool[fields[1]]);
        let is_validated =
            value.value_kind() == ValueKind::Enum && !context.keeps_unknown_enum_values(fields[1]);
        p.emit(
            vec![
                sub("strict", u8::from(context.checks_utf8(field))),
                sub("validate", u8::from(is_validated)),
                sub("key_wire", key.kind() as i32),
                sub("value_wire", value.kind() as i32),
                sub("is_lite", u8::from(context.is_lite(node.file))),
            ],
            r#"
            {::_pbi::TcParser::GetMapAuxInfo(
                $strict$, $validate$, $key_wire$, $value_wire$, $is_lite$)},
            "#,
        );
    }

    /// Writes the lengths of the names in octal and then the names.
    fn write_names(&self, p: &mut Printer) {
        let Some((sizes, names)) = self.table.names.split_first() else {
            return;
        };
        let sizes = sizes.iter().map(|size| format!("\\{size:o}"));
        p.format("\"$1$\"\n", &[&sizes.collect::<String>()]);
        for name in names {
            p.format("\"$1$\"\n", &[&String::from_utf8_lossy(name)]);
        }
    }
}
