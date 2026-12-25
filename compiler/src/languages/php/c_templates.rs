//! Templates for the C code of the PHP extension.

pub(crate) const FILE_HEAD: &str = r#"// This file is generated from the .proto files for the well-known
// types. Do not edit!

ZEND_BEGIN_ARG_INFO_EX(arginfo_lookup, 0, 0, 1)
  ZEND_ARG_INFO(0, key)
ZEND_END_ARG_INFO()

"#;

pub(crate) const DESCRIPTOR_START: &str = r#"/* $filename$ */

zend_class_entry* $metadata_c_name$_ce;

const char $c_name$_descriptor [$size$] = {
"#;

pub(crate) const ADD_DESCRIPTOR: &str = r#"};

static void $c_name$_AddDescriptor() {
  if (DescriptorPool_HasFile("$filename$")) return;
"#;

pub(crate) const METADATA_CLASS: &str = r#"  DescriptorPool_AddDescriptor("$filename$", $c_name$_descriptor,
                               sizeof($c_name$_descriptor));
}

static PHP_METHOD($metadata_c_name$, initOnce) {
  $c_name$_AddDescriptor();
}

static zend_function_entry $metadata_c_name$_methods[] = {
  PHP_ME($metadata_c_name$, initOnce, arginfo_void, ZEND_ACC_PUBLIC | ZEND_ACC_STATIC)
  ZEND_FE_END
};

static void $metadata_c_name$_ModuleInit() {
  zend_class_entry tmp_ce;

  INIT_CLASS_ENTRY(tmp_ce, "$metadata_classname$",
                   $metadata_c_name$_methods);

  $metadata_c_name$_ce = zend_register_internal_class(&tmp_ce);
}

"#;

pub(crate) const ENUM_CLASS: &str = r#"/* $c_name$ */

zend_class_entry* $c_name$_ce;

PHP_METHOD($c_name$, name) {
  $file_c_name$_AddDescriptor();
  const upb_DefPool *symtab = DescriptorPool_GetSymbolTable();
  const upb_EnumDef *e = upb_DefPool_FindEnumByName(symtab, "$name$");
  zend_long value;
  if (zend_parse_parameters(ZEND_NUM_ARGS(), "l", &value) ==
      FAILURE) {
    return;
  }
  const upb_EnumValueDef* ev =
      upb_EnumDef_FindValueByNumber(e, value);
  if (!ev) {
    zend_throw_exception_ex(NULL, 0,
                            "$php_name$ has no name "
                            "defined for value " ZEND_LONG_FMT ".",
                            value);
    return;
  }
  RETURN_STRING(upb_EnumValueDef_Name(ev));
}

PHP_METHOD($c_name$, value) {
  $file_c_name$_AddDescriptor();
  const upb_DefPool *symtab = DescriptorPool_GetSymbolTable();
  const upb_EnumDef *e = upb_DefPool_FindEnumByName(symtab, "$name$");
  char *name = NULL;
  size_t name_len;
  if (zend_parse_parameters(ZEND_NUM_ARGS(), "s", &name,
                            &name_len) == FAILURE) {
    return;
  }
  const upb_EnumValueDef* ev = upb_EnumDef_FindValueByNameWithSize(
      e, name, name_len);
  if (!ev) {
    zend_throw_exception_ex(NULL, 0,
                            "$php_name$ has no value "
                            "defined for name %s.",
                            name);
    return;
  }
  RETURN_LONG(upb_EnumValueDef_Number(ev));
}

static zend_function_entry $c_name$_phpmethods[] = {
  PHP_ME($c_name$, name, arginfo_lookup, ZEND_ACC_PUBLIC | ZEND_ACC_STATIC)
  PHP_ME($c_name$, value, arginfo_lookup, ZEND_ACC_PUBLIC | ZEND_ACC_STATIC)
  ZEND_FE_END
};

static void $c_name$_ModuleInit() {
  zend_class_entry tmp_ce;

  INIT_CLASS_ENTRY(tmp_ce, "$php_name$",
                   $c_name$_phpmethods);

  $c_name$_ce = zend_register_internal_class(&tmp_ce);
"#;

pub(crate) const ENUM_VALUE: &str = r#"  zend_declare_class_constant_long($c_name$_ce, "$name$",
                                   strlen("$name$"), $num$);
"#;

pub(crate) const MESSAGE_START: &str = r#"/* $c_name$ */

zend_class_entry* $c_name$_ce;

static PHP_METHOD($c_name$, __construct) {
  $file_c_name$_AddDescriptor();
  zim_Message___construct(INTERNAL_FUNCTION_PARAM_PASSTHRU);
}

"#;

pub(crate) const ACCESSORS: &str = r#"static PHP_METHOD($c_name$, get$camel_name$) {
  Message* intern = (Message*)Z_OBJ_P(getThis());
  const upb_FieldDef *f = upb_MessageDef_FindFieldByName(
      intern->desc->msgdef, "$name$");
  zval ret;
  Message_get(intern, f, &ret);
  RETURN_COPY_VALUE(&ret);
}

static PHP_METHOD($c_name$, set$camel_name$) {
  Message* intern = (Message*)Z_OBJ_P(getThis());
  const upb_FieldDef *f = upb_MessageDef_FindFieldByName(
      intern->desc->msgdef, "$name$");
  zval *val;
  if (zend_parse_parameters(ZEND_NUM_ARGS(), "z", &val)
      == FAILURE) {
    return;
  }
  Message_set(intern, f, val);
  RETURN_COPY(getThis());
}

"#;

pub(crate) const PRESENCE: &str = r#"static PHP_METHOD($c_name$, has$camel_name$) {
  Message* intern = (Message*)Z_OBJ_P(getThis());
  const upb_FieldDef *f = upb_MessageDef_FindFieldByName(
      intern->desc->msgdef, "$name$");
  RETVAL_BOOL(upb_Message_HasFieldByDef(intern->msg, f));
}

"#;

pub(crate) const ONEOF_CASE: &str = r#"static PHP_METHOD($c_name$, get$camel_name$) {
  Message* intern = (Message*)Z_OBJ_P(getThis());
  const upb_OneofDef *oneof = upb_MessageDef_FindOneofByName(
      intern->desc->msgdef, "$name$");
  const upb_FieldDef *field = 
      upb_Message_WhichOneofByDef(intern->msg, oneof);
  RETURN_STRING(field ? upb_FieldDef_Name(field) : "");
}
"#;

pub(crate) const ANY_ARGUMENTS: &str = r#"ZEND_BEGIN_ARG_INFO_EX(arginfo_is, 0, 0, 1)
  ZEND_ARG_INFO(0, proto)
ZEND_END_ARG_INFO()

"#;

pub(crate) const TIMESTAMP_ARGUMENTS: &str = r#"ZEND_BEGIN_ARG_INFO_EX(arginfo_timestamp_fromdatetime, 0, 0, 1)
  ZEND_ARG_INFO(0, datetime)
ZEND_END_ARG_INFO()

"#;

pub(crate) const METHODS_START: &str = r#"static zend_function_entry $c_name$_phpmethods[] = {
  PHP_ME($c_name$, __construct, arginfo_construct, ZEND_ACC_PUBLIC)
"#;

pub(crate) const ACCESSOR_ENTRIES: &str = r#"  PHP_ME($c_name$, get$camel_name$, arginfo_void, ZEND_ACC_PUBLIC)
  PHP_ME($c_name$, set$camel_name$, arginfo_setter, ZEND_ACC_PUBLIC)
"#;

pub(crate) const PRESENCE_ENTRY: &str = r#"  PHP_ME($c_name$, has$camel_name$, arginfo_void, ZEND_ACC_PUBLIC)
"#;

pub(crate) const ONEOF_ENTRY: &str = r#"  PHP_ME($c_name$, get$camel_name$, arginfo_void, ZEND_ACC_PUBLIC)
"#;

pub(crate) const ANY_ENTRIES: &str = r#"  PHP_ME($c_name$, is, arginfo_is, ZEND_ACC_PUBLIC)
  PHP_ME($c_name$, pack, arginfo_setter, ZEND_ACC_PUBLIC)
  PHP_ME($c_name$, unpack, arginfo_void, ZEND_ACC_PUBLIC)
"#;

pub(crate) const TIMESTAMP_ENTRIES: &str = r#"  PHP_ME($c_name$, fromDateTime, arginfo_timestamp_fromdatetime, ZEND_ACC_PUBLIC)
  PHP_ME($c_name$, toDateTime, arginfo_void, ZEND_ACC_PUBLIC)
"#;

pub(crate) const MESSAGE_END: &str = r#"  ZEND_FE_END
};

static void $c_name$_ModuleInit() {
  zend_class_entry tmp_ce;

  INIT_CLASS_ENTRY(tmp_ce, "$php_name$",
                   $c_name$_phpmethods);

  $c_name$_ce = zend_register_internal_class(&tmp_ce);
  $c_name$_ce->ce_flags |= ZEND_ACC_FINAL;
  $c_name$_ce->create_object = Message_create;
  zend_do_inheritance($c_name$_ce, message_ce);
}

"#;
