//! Services. Only files with the option `java_generic_services` have code
//! for them.

use crate::analyzer::pool::{Method, Service, ServiceId};
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{write_method, write_service};
use crate::languages::java::headers::GENERATED_ANNOTATION;
use crate::languages::java::names::underscores_to_camel_case;
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

struct ServiceGenerator<'a> {
    context: &'a Context<'a>,
    node: &'a Service,
    /// Every method with its variables.
    methods: Vec<Variables>,
}

const DESCRIPTOR_FOR_TYPE: &str = r"
    public final com.google.protobuf.Descriptors.ServiceDescriptor
        getDescriptorForType() {
      return getDescriptor();
    }
";

const SIGNATURE: &str = r"void $method$(
    com.google.protobuf.RpcController controller,
    $input$ request,
    com.google.protobuf.RpcCallback<$output$> done)";

const BLOCKING_SIGNATURE: &str = r"
public $output$ $method$(
    com.google.protobuf.RpcController controller,
    $input$ request)
    throws com.google.protobuf.ServiceException";

/// End of a method that finds methods by index.
const END_OF_SWITCH: &str = r#"
        default:
          throw new java.lang.AssertionError("Can't get here.");
      }
    }

"#;

pub fn write(cx: &Context, id: ServiceId, p: &mut Printer) {
    let node = &cx.pool[id];
    let methods = node.methods.iter().enumerate();
    let methods = methods.map(|(i, id)| method_variables(cx, i, &cx.pool[*id]));
    let service = ServiceGenerator {
        context: cx,
        node,
        methods: methods.collect(),
    };
    let is_own_file = cx.classes.service_has_own_file(id);
    write_service(cx, id, p);
    if is_own_file {
        p.write(GENERATED_ANNOTATION);
    }
    let index = node.path.last().copied().unwrap_or(0);
    let mut variables = Variables::default();
    variables.add("static", if is_own_file { "" } else { "static" });
    variables.add("simple_name", &node.name);
    variables.add("full_name", &node.full_name);
    variables.add("classname", cx.classes.service(id));
    variables.add("file", cx.classes.file(node.file));
    variables.add("service_index", index.to_string());
    variables.with(p, |p| {
        p.write(
            r"
                public $static$ abstract class $simple_name$
                    implements com.google.protobuf.Service {
            ",
        );
        p.with_indent(|p| service.write_members(p));
        p.write("}\n\n");
    });
}

fn method_variables(cx: &Context, index: usize, method: &Method) -> Variables {
    let class = |id| cx.classes.message(id);
    let mut variables = Variables::default();
    variables.add("index", index.to_string());
    variables.add("method", underscores_to_camel_case(&method.name, false));
    variables.add("input", method.input_type.map_or(String::new(), class));
    variables.add("output", method.output_type.map_or(String::new(), class));
    variables
}

impl ServiceGenerator<'_> {
    fn write_members(&self, p: &mut Printer) {
        p.write("protected $simple_name$() {}\n\npublic interface Interface {\n");
        p.with_indent(|p| self.write_abstract_methods(p));
        p.write("}\n\n");
        self.write_reflective_service(p);
        self.write_reflective_blocking_service(p);
        self.write_abstract_methods(p);
        p.write(
            r"
                public static final
                    com.google.protobuf.Descriptors.ServiceDescriptor
                    getDescriptor() {
                  return $file$.getDescriptor().getService($service_index$);
                }
            ",
        );
        p.write(DESCRIPTOR_FOR_TYPE);
        self.write_call_method(p);
        self.write_prototypes(p);
        self.write_stub(p);
        self.write_blocking_stub(p);
        p.write("\n// @@protoc_insertion_point(class_scope:$full_name$)\n");
    }

    fn for_each_method(&self, p: &mut Printer, write: impl Fn(&mut Printer)) {
        for variables in &self.methods {
            variables.with(p, &write);
        }
    }

    fn write_abstract_methods(&self, p: &mut Printer) {
        for (id, variables) in self.node.methods.iter().zip(&self.methods) {
            write_method(self.context, *id, p);
            variables.with(p, |p| {
                p.write("public abstract ");
                p.write(SIGNATURE);
                p.write(";\n\n");
            });
        }
    }

    fn write_reflective_service(&self, p: &mut Printer) {
        p.write(
            r"
                public static com.google.protobuf.Service newReflectiveService(
                    final Interface impl) {
                  return new $simple_name$() {
            ",
        );
        p.with_indent(|p| {
            p.with_indent(|p| {
                self.for_each_method(p, |p| {
                    p.write("@java.lang.Override\npublic  ");
                    p.write(SIGNATURE);
                    p.write(" {\n  impl.$method$(controller, request, done);\n}\n\n");
                });
            });
        });
        p.write("  };\n}\n\n");
    }

    fn write_reflective_blocking_service(&self, p: &mut Printer) {
        p.write(
            r"
                public static com.google.protobuf.BlockingService
                    newReflectiveBlockingService(final BlockingInterface impl) {
                  return new com.google.protobuf.BlockingService() {
            ",
        );
        p.with_indent(|p| {
            p.with_indent(|p| {
                p.write(DESCRIPTOR_FOR_TYPE);
                self.write_call_blocking_method(p);
                self.write_prototypes(p);
            });
        });
        p.write("  };\n}\n\n");
    }

    fn write_call_method(&self, p: &mut Printer) {
        p.write(
            r#"

                public final void callMethod(
                    com.google.protobuf.Descriptors.MethodDescriptor method,
                    com.google.protobuf.RpcController controller,
                    com.google.protobuf.Message request,
                    com.google.protobuf.RpcCallback<
                      com.google.protobuf.Message> done) {
                  if (method.getService() != getDescriptor()) {
                    throw new java.lang.IllegalArgumentException(
                      "Service.callMethod() given method descriptor for wrong " +
                      "service type.");
                  }
                  switch(method.getIndex()) {
            "#,
        );
        self.for_each_method(p, |p| {
            p.write(
                r"
                        case $index$:
                          this.$method$(controller, ($input$)request,
                            com.google.protobuf.RpcUtil.<$output$>specializeCallback(
                              done));
                          return;
                ",
            );
        });
        p.write(END_OF_SWITCH);
    }

    fn write_call_blocking_method(&self, p: &mut Printer) {
        p.write(
            r#"

                public final com.google.protobuf.Message callBlockingMethod(
                    com.google.protobuf.Descriptors.MethodDescriptor method,
                    com.google.protobuf.RpcController controller,
                    com.google.protobuf.Message request)
                    throws com.google.protobuf.ServiceException {
                  if (method.getService() != getDescriptor()) {
                    throw new java.lang.IllegalArgumentException(
                      "Service.callBlockingMethod() given method descriptor for " +
                      "wrong service type.");
                  }
                  switch(method.getIndex()) {
            "#,
        );
        self.for_each_method(p, |p| {
            p.write(
                "    case $index$:\n      return impl.$method$(controller, ($input$)request);\n",
            );
        });
        p.write(END_OF_SWITCH);
    }

    fn write_prototypes(&self, p: &mut Printer) {
        self.write_prototype(
            "Request",
            "    case $index$:\n      return $input$.getDefaultInstance();\n",
            p,
        );
        self.write_prototype(
            "Response",
            "    case $index$:\n      return $output$.getDefaultInstance();\n",
            p,
        );
    }

    fn write_prototype(&self, kind: &str, case: &str, p: &mut Printer) {
        p.write_with(
            &[("request_or_response", kind)],
            r#"
                public final com.google.protobuf.Message
                    get$request_or_response$Prototype(
                    com.google.protobuf.Descriptors.MethodDescriptor method) {
                  if (method.getService() != getDescriptor()) {
                    throw new java.lang.IllegalArgumentException(
                      "Service.get$request_or_response$Prototype() given method " +
                      "descriptor for wrong service type.");
                  }
                  switch(method.getIndex()) {
            "#,
        );
        self.for_each_method(p, |p| p.write(case));
        p.write(END_OF_SWITCH);
    }

    fn write_stub(&self, p: &mut Printer) {
        p.write(
            r"
                public static Stub newStub(
                    com.google.protobuf.RpcChannel channel) {
                  return new Stub(channel);
                }

                public static final class Stub extends $classname$ implements Interface {
                  private Stub(com.google.protobuf.RpcChannel channel) {
                    this.channel = channel;
                  }

                  private final com.google.protobuf.RpcChannel channel;

                  public com.google.protobuf.RpcChannel getChannel() {
                    return channel;
                  }
            ",
        );
        p.with_indent(|p| {
            self.for_each_method(p, |p| {
                p.write("\npublic  ");
                p.write(SIGNATURE);
                p.write(" {\n");
                p.write(
                    r"
                          channel.callMethod(
                            getDescriptor().getMethod($index$),
                            controller,
                            request,
                            $output$.getDefaultInstance(),
                            com.google.protobuf.RpcUtil.generalizeCallback(
                              done,
                              $output$.class,
                              $output$.getDefaultInstance()));
                        }
                    ",
                );
            });
        });
        p.write("}\n\n");
    }

    fn write_blocking_stub(&self, p: &mut Printer) {
        p.write(
            r"
                public static BlockingInterface newBlockingStub(
                    com.google.protobuf.BlockingRpcChannel channel) {
                  return new BlockingStub(channel);
                }

            ",
        );
        p.write("public interface BlockingInterface {");
        p.with_indent(|p| {
            self.for_each_method(p, |p| {
                p.print(&[], BLOCKING_SIGNATURE);
                p.write(";\n");
            });
        });
        p.write(
            r"
                }

                private static final class BlockingStub implements BlockingInterface {
                  private BlockingStub(com.google.protobuf.BlockingRpcChannel channel) {
                    this.channel = channel;
                  }

                  private final com.google.protobuf.BlockingRpcChannel channel;
            ",
        );
        p.with_indent(|p| {
            self.for_each_method(p, |p| {
                p.print(&[], BLOCKING_SIGNATURE);
                p.write(" {\n");
                p.write(
                    r"
                          return ($output$) channel.callBlockingMethod(
                            getDescriptor().getMethod($index$),
                            controller,
                            request,
                            $output$.getDefaultInstance());
                        }

                    ",
                );
            });
        });
        p.write("}\n");
    }
}
