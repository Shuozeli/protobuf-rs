//! Services, for files with the option `cc_generic_services`.

use crate::analyzer::pool::{MessageId, MethodId, ServiceId};
use crate::generator::{call, sub, Printer, Sub};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::variable::{self, variable, Variable};

/// Writes the code of one service.
pub struct ServiceGenerator<'c> {
    context: &'c Context<'c>,
    id: ServiceId,
    variables: Vec<Variable>,
}

/// The two methods that return a prototype.
#[derive(Clone, Copy)]
enum Side {
    Request,
    Response,
}

impl<'c> ServiceGenerator<'c> {
    /// The index is the one among the services of the file.
    pub fn new(context: &'c Context<'c>, id: ServiceId, index: usize) -> Self {
        let node = &context.pool[id];
        let descriptors = context.unique_name("file_level_service_descriptors", node.file);
        let variables = vec![
            variable("classname", &node.name),
            variable("index", index),
            variable("file_level_service_descriptors", descriptors),
        ];
        Self {
            context,
            id,
            variables,
        }
    }

    fn methods(&self) -> impl Iterator<Item = (usize, MethodId)> + 'c {
        let methods = self.context.pool[self.id].methods.iter();
        methods.copied().enumerate()
    }

    fn class_name(&self, message: Option<MessageId>) -> String {
        let name = message.map(|id| self.context.qualified_class_name(id));
        name.unwrap_or_default()
    }

    fn method_variables(&self, method: MethodId) -> Vec<Sub<'static>> {
        let node = &self.context.pool[method];
        vec![
            sub("name", &node.name),
            sub("input", self.class_name(node.input_type)),
            sub("output", self.class_name(node.output_type)),
        ]
    }

    pub fn write_declarations(&self, p: &mut Printer) {
        variable::with(p, &self.variables, |p| {
            p.emit(
                vec![
                    call("virts", |p| self.write_signatures(p, "virtual", "")),
                    call("impls", |p| self.write_signatures(p, "", "override")),
                    sub("done_t", "::google::protobuf::Closure*"),
                ],
                r#"
                class $classname$_Stub;
                class $dllexport_decl $$classname$ : public $pb$::Service {
                 protected:
                  $classname$() = default;

                 public:
                  using Stub = $classname$_Stub;

                  $classname$(const $classname$&) = delete;
                  $classname$& operator=(const $classname$&) = delete;
                  virtual ~$classname$() = default;

                  static const $pb$::ServiceDescriptor* $nonnull$ descriptor();

                  $virts$;

                  // implements Service ----------------------------------------------
                  const $pb$::ServiceDescriptor* $nonnull$ GetDescriptor() override;

                  void CallMethod(
                      const $pb$::MethodDescriptor* $nonnull$ method,
                      $pb$::RpcController* $nullable$ controller,
                      const $pb$::Message* $nonnull$ request,
                      $pb$::Message* $nonnull$ response,
                      $done_t$ $nullable$ done) override;

                  const $pb$::Message& GetRequestPrototype(
                      const $pb$::MethodDescriptor* $nonnull$ method) const override;

                  const $pb$::Message& GetResponsePrototype(
                      const $pb$::MethodDescriptor* $nonnull$ method) const override;
                };

                class $dllexport_decl $$classname$_Stub final : public $classname$ {
                 public:
                  $classname$_Stub($pb$::RpcChannel* $nullable$ channel);
                  $classname$_Stub($pb$::RpcChannel* $nullable$ channel,
                                   $pb$::Service::ChannelOwnership ownership);

                  $classname$_Stub(const $classname$_Stub&) = delete;
                  $classname$_Stub& operator=(const $classname$_Stub&) = delete;

                  ~$classname$_Stub() override;

                  inline $pb$::RpcChannel* $nullable$ channel() { return channel_; }

                  // implements $classname$ ------------------------------------------
                  $impls$;

                 private:
                  $pb$::RpcChannel* $nullable$ channel_;
                  bool owns_channel_;
                };
                "#,
            );
        });
    }

    fn write_signatures(&self, p: &mut Printer, prefix: &str, suffix: &str) {
        for (_, method) in self.methods() {
            let mut variables = self.method_variables(method);
            variables.push(sub("virtual", prefix));
            variables.push(sub("override", suffix));
            p.emit(
                variables,
                r#"
                $virtual $void $name$($pb$::RpcController* $nullable$ controller,
                                      const $input$* $nonnull$ request,
                                      $output$* $nonnull$ response,
                                      ::google::protobuf::Closure* $nullable$ done)$ override$;
                "#,
            );
        }
    }

    pub fn write_implementation(&self, p: &mut Printer) {
        variable::with(p, &self.variables, |p| {
            p.emit(
                vec![
                    call("no_impl_methods", |p| self.write_default_methods(p)),
                    call("call_method", |p| self.write_call_method(p)),
                    call("get_request", |p| self.write_prototypes(p, Side::Request)),
                    call("get_response", |p| self.write_prototypes(p, Side::Response)),
                    call("stub_methods", |p| self.write_stub_methods(p)),
                ],
                r#"
                const $pb$::ServiceDescriptor* $nonnull$ $classname$::descriptor() {
                  $pbi$::AssignDescriptors(&$desc_table$);
                  return $file_level_service_descriptors$[$index$];
                }

                const $pb$::ServiceDescriptor* $nonnull$ $classname$::GetDescriptor() {
                  return descriptor();
                }

                $no_impl_methods$;

                $call_method$;

                $get_request$;

                $get_response$;

                $classname$_Stub::$classname$_Stub($pb$::RpcChannel* $nullable$ channel)
                    : channel_(channel), owns_channel_(false) {}

                $classname$_Stub::$classname$_Stub(
                    $pb$::RpcChannel* $nullable$ channel,
                    $pb$::Service::ChannelOwnership ownership)
                    : channel_(channel),
                      owns_channel_(ownership == $pb$::Service::STUB_OWNS_CHANNEL) {}

                $classname$_Stub::~$classname$_Stub() {
                  if (owns_channel_) delete channel_;
                }

                $stub_methods$;
                "#,
            );
        });
    }

    fn write_default_methods(&self, p: &mut Printer) {
        for (_, method) in self.methods() {
            p.emit(
                self.method_variables(method),
                r#"
                void $classname$::$name$($pb$::RpcController* $nullable$ controller,
                                         const $input$* $nonnull$,
                                         $output$* $nonnull$,
                                         ::google::protobuf::Closure* $nullable$ done) {
                  controller->SetFailed("Method $name$() not implemented.");
                  done->Run();
                }
                "#,
            );
        }
    }

    fn write_call_method(&self, p: &mut Printer) {
        p.emit(
            vec![call("cases", |p| self.write_call_cases(p))],
            r#"
            void $classname$::CallMethod(
                const $pb$::MethodDescriptor* $nonnull$ method,
                $pb$::RpcController* $nullable$ controller,
                const $pb$::Message* $nonnull$ request,
                $pb$::Message* $nonnull$ response, ::google::protobuf::Closure* $nullable$ done) {

            ABSL_DCHECK_EQ(method->service(),
                           $file_level_service_descriptors$[$index$]);
            switch (method->index()) {
              $cases$;

              default:
                ABSL_LOG(FATAL) << "Bad method index; this should never happen.";
                break;
            }
          }
          "#,
        );
    }

    fn write_call_cases(&self, p: &mut Printer) {
        for (index, method) in self.methods() {
            let mut variables = self.method_variables(method);
            variables.push(sub("index", index));
            p.emit(
                variables,
                r#"
                case $index$:
                  this->$name$(controller, $pb$::DownCastMessage<$input$>(request),
                               $pb$::DownCastMessage<$output$>(response), done);
                  break;
                "#,
            );
        }
    }

    fn write_prototypes(&self, p: &mut Printer, side: Side) {
        let write_cases = |p: &mut Printer| {
            for (index, method) in self.methods() {
                let node = &self.context.pool[method];
                let message = match side {
                    Side::Request => node.input_type,
                    Side::Response => node.output_type,
                };
                p.emit(
                    vec![sub("index", index), sub("type", self.class_name(message))],
                    r#"
                    case $index$:
                      return $type$::default_instance();
                    "#,
                );
            }
        };
        let (method, parameter) = match side {
            Side::Request => ("Request", "input"),
            Side::Response => ("Response", "output"),
        };
        p.emit(
            vec![
                sub("which", method),
                sub("which_type", parameter),
                call("cases", write_cases),
            ],
            r#"
            const $pb$::Message& $classname$::Get$which$Prototype(
                const $pb$::MethodDescriptor* $nonnull$ method) const {
              ABSL_DCHECK_EQ(method->service(), descriptor());
              switch (method->index()) {
                $cases$;

                default:
                  ABSL_LOG(FATAL) << "Bad method index; this should never happen.";
                  return *$pb$::MessageFactory::generated_factory()->GetPrototype(
                      method->$which_type$_type());
              }
            }
            "#,
        );
    }

    fn write_stub_methods(&self, p: &mut Printer) {
        for (index, method) in self.methods() {
            let mut variables = self.method_variables(method);
            variables.push(sub("index", index));
            p.emit(
                variables,
                r#"
                void $classname$_Stub::$name$(
                    $pb$::RpcController* $nullable$ controller,
                    const $input$* $nonnull$ request, $output$* $nonnull$ response,
                    ::google::protobuf::Closure* $nullable$ done) {
                  channel_->CallMethod(descriptor()->method($index$), controller,
                                       request, response, done);
                }
                "#,
            );
        }
    }
}
