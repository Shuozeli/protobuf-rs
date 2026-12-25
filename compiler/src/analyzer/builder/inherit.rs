//! Computes the features every element of a file ends up with.

use super::options::call_with_options_type;
use super::*;

impl FileBuilder<'_, '_> {
    pub(super) fn resolve_features(&mut self) {
        let elements = self.pool().elements(self.file);
        for element in &elements {
            let element = *element;
            call_with_options_type!(self.resolve_element_features(element));
        }
        for element in elements {
            if let Element::Field(id) = element {
                self.apply_field_features(id);
            }
        }
    }

    fn resolve_element_features<O: ElementOptions>(&mut self, element: Element) {
        let parent = self.parent_features(element);
        let settings = O::settings_mut(self.pool_mut(), element);
        let own = settings
            .options
            .as_mut()
            .and_then(|options| options.features_mut().take());
        settings.own_features = own.clone();
        settings.features = Arc::default();

        let path = self.pool().path_of(element);
        let location = match element {
            Element::File(_) => ErrorLocation::Editions,
            _ => ErrorLocation::Name,
        };
        if own.is_some() && self.edition.is_legacy() {
            self.error(&path, location, "Features are only valid under editions.");
        }
        let mut features = own.unwrap_or_default();
        if let Element::Field(id) = element {
            self.infer_legacy_features(id, &mut features);
        }
        let Some(resolver) = &self.resolver else {
            return;
        };
        let has_own = features != FeatureSet::default();
        let merged = match element {
            Element::File(_) if !has_own => Ok(resolver.defaults.clone()),
            Element::File(_) => resolver.merge(&resolver.defaults, &features).map(Arc::new),
            _ if !has_own => Ok(parent),
            _ => resolver.merge(&parent, &features).map(Arc::new),
        };
        match merged {
            Ok(merged) => O::settings_mut(self.pool_mut(), element).features = merged,
            Err(message) => self.error(&path, location, message),
        }
    }

    fn parent_features(&self, element: Element) -> Arc<FeatureSet> {
        let pool = self.pool();
        let message_or_file =
            |message: Option<MessageId>| message.map_or(Element::File(self.file), Element::Message);
        let parent = match element {
            Element::File(_) => return Arc::default(),
            Element::Message(id) => message_or_file(pool[id].containing_type),
            Element::Enum(id) => message_or_file(pool[id].containing_type),
            Element::EnumValue(id) => Element::Enum(pool[id].parent),
            Element::Oneof(id) => Element::Message(pool[id].containing_type),
            Element::ExtensionRange(id, _) => Element::Message(id),
            Element::Service(_) => Element::File(self.file),
            Element::Method(id) => Element::Service(pool[id].service),
            Element::Field(id) => {
                let field = &pool[id];
                match field.containing_oneof {
                    Some(oneof) => Element::Oneof(oneof),
                    None if field.is_extension => message_or_file(field.extension_scope),
                    None => message_or_file(field.containing_type),
                }
            }
        };
        pool.features_of(parent).clone()
    }

    /// Expresses proto2 and proto3 syntax as features.
    fn infer_legacy_features(&self, id: FieldId, features: &mut FeatureSet) {
        let field = &self.pool()[id];
        let options = field.settings.options.as_ref();
        if options.is_some_and(|o| o.ctype == Some(FieldCType::Cord)) {
            builtin::infer_cpp_cord(&mut features.unknown_fields);
        }
        if !self.edition.is_legacy() {
            return;
        }
        if field.declared_label == Some(FieldLabel::Required) {
            features.field_presence = Some(FieldPresence::LegacyRequired);
        }
        if field.declared_type == Some(FieldType::Group) {
            features.message_encoding = Some(MessageEncoding::Delimited);
        }
        match options.and_then(|o| o.packed) {
            Some(true) => {
                features.repeated_field_encoding = Some(RepeatedFieldEncoding::Packed);
            }
            Some(false) if self.edition == Edition::PROTO3 => {
                features.repeated_field_encoding = Some(RepeatedFieldEncoding::Expanded);
            }
            _ => {}
        }
    }

    /// Adjusts label and type to the features.
    fn apply_field_features(&mut self, id: FieldId) {
        let pool = self.pool();
        let field = &pool[id];
        let is_map_entry =
            |message: Option<MessageId>| message.is_some_and(|m| pool.is_map_entry(m));
        let is_required = field.is_required() && field.label == FieldLabel::Optional;
        let is_group = field.field_type == Some(FieldType::Message)
            && field.settings.features.message_encoding == Some(MessageEncoding::Delimited)
            && !is_map_entry(field.containing_type)
            && !is_map_entry(field.message_type);
        let field = &mut self.pool_mut()[id];
        if is_required {
            field.label = FieldLabel::Required;
        }
        if is_group {
            field.field_type = Some(FieldType::Group);
        }
        field.legacy_ctype = field.settings.options.as_mut().and_then(|o| o.ctype.take());
    }
}
