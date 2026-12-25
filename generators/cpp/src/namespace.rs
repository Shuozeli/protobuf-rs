//! Opens and closes C++ namespaces.

use protoc_rs_generator::{sub, Printer};

/// The namespaces that are open at the moment.
#[derive(Debug, Default)]
pub struct NamespaceOpener {
    open: Vec<String>,
}

impl NamespaceOpener {
    /// Opens a namespace such as `::a::b`, after closing the others.
    pub fn change_to(&mut self, p: &mut Printer, name: &str) {
        let names = name.split("::").filter(|name| !name.is_empty());
        let new: Vec<String> = names.map(str::to_string).collect();
        let pairs = self.open.iter().zip(&new);
        let common = pairs.take_while(|(old, new)| old == new).count();
        for name in self.open[common..].iter().rev() {
            p.emit(
                vec![sub("ns", name)],
                r#"
                }  // namespace $ns$
                "#,
            );
        }
        for name in &new[common..] {
            p.emit(
                vec![sub("ns", name)],
                r#"
                namespace $ns$ {
                "#,
            );
        }
        self.open = new;
    }

    pub fn close(mut self, p: &mut Printer) {
        self.change_to(p, "");
    }
}
