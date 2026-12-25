//! The function that looks for missing required fields.

use protoc_rs_generator::{call, sub, Printer};

use super::MessageGenerator;

impl MessageGenerator<'_> {
    pub(super) fn needs_is_initialized(&self) -> bool {
        let mut fields = self.fields.values();
        self.has_extension_ranges()
            || self.has_required_fields()
            || fields.any(|field| field.needs_is_initialized())
    }

    /// The expression for whether the hasbit of a required field is missing.
    pub(super) fn missing_required_condition(&self) -> String {
        let mut masks = vec![0u32; self.layout.hasbit_words()];
        for id in &self.layout.order {
            if let Some(index) = self.layout.hasbit(*id) {
                if self.context.pool[*id].is_required() {
                    masks[index / 32] |= 1 << (index % 32);
                }
            }
        }
        let masks = masks.into_iter().enumerate().filter(|(_, mask)| *mask != 0);
        let to_text =
            |(index, mask)| format!("((has_bits[{index}] & 0x{mask:08x}) ^ 0x{mask:08x})");
        let parts: Vec<String> = masks.map(to_text).collect();
        if let [only] = parts.as_slice() {
            format!("{only} != 0")
        } else {
            format!("({}) != 0", parts.join("\n       | "))
        }
    }

    fn write_oneof_checks(&self, p: &mut Printer) {
        for oneof in self.oneofs() {
            let ids = self.oneof_fields(oneof);
            if !ids.iter().any(|id| self.field(*id).needs_is_initialized()) {
                continue;
            }
            let name = self.oneof_name(oneof);
            let write_cases = |p: &mut Printer| {
                for id in ids {
                    p.emit(
                        vec![
                            sub("Name", self.camel_case_name(*id)),
                            call("body", |p| self.field(*id).is_initialized(p)),
                        ],
                        r#"
                        case k$Name$: {
                          $body$;
                          break;
                        }
                        "#,
                    );
                }
            };
            p.emit(
                vec![
                    sub("name", name),
                    sub("NAME", name.to_ascii_uppercase()),
                    call("cases", write_cases),
                ],
                r#"
                switch (this_.$name$_case()) {
                  $cases$;
                  case $NAME$_NOT_SET: {
                    break;
                  }
                }
                "#,
            );
        }
    }

    pub(super) fn write_is_initialized(&self, p: &mut Printer) {
        if !self.needs_is_initialized() || self.has_simple_base_class() {
            return;
        }
        let write_extensions = |p: &mut Printer| {
            if self.has_extension_ranges() {
                p.emit(
                    vec![],
                    r#"
                    if (!this_.$extensions$.IsInitialized(this_,
                                                          &default_instance())) {
                      return false;
                    }
                    "#,
                );
            }
        };
        let write_required = |p: &mut Printer| {
            if self.has_required_fields() {
                p.emit(
                    vec![],
                    r#"
                    if (_Internal::MissingRequiredFields(this_.$has_bits$)) {
                      return false;
                    }
                    "#,
                );
            }
        };
        let write_members = |p: &mut Printer| {
            for id in &self.layout.order {
                self.field(*id).is_initialized(p);
            }
        };
        p.emit(
            vec![
                call("test_extensions", write_extensions),
                call("test_required_fields", write_required),
                call("test_ordinary_fields", write_members),
                call("test_oneof_fields", |p| self.write_oneof_checks(p)),
            ],
            r#"
            PROTOBUF_NOINLINE bool $Msg$::IsInitializedImpl(
                const MessageLite& msg) {
              auto& this_ = static_cast<const $Msg$&>(msg);
              $test_extensions$;
              $test_required_fields$;
              $test_ordinary_fields$;
              $test_oneof_fields$;
              return true;
            }
            "#,
        );
    }
}
