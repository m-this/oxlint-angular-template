use oxlint_angular_template_syntax::{Allocator, component_file, limits};

use super::super::syntax_tree::Tree;

fn tree(source: &str) -> Tree {
    Tree::from_estree(&component_file(&Allocator::default(), source).unwrap().estree_json())
}

#[test]
fn reads_nodes_with_their_values_and_places() {
    let source = "// é\nconst a = 'b\\n\\'é\"', c = [, /d/g];";
    let tree = tree(source);
    let nodes = tree.nodes.iter().enumerate().map(|(id, node)| {
        let text = tree.span(id).slice(source);
        format!("{} {:?}..{} {text}\n  {:?}\n", node.kind, node.parent, node.end, node.values)
    });
    insta::assert_snapshot!(nodes.collect::<String>());
}

#[test]
fn reads_deep_code_without_recursion() {
    // Members are not limited as brackets are
    let depth = 5000;
    let thread = std::thread::Builder::new().stack_size(limits::STACK_BYTES_MIN);
    let read = thread.spawn(move || {
        let tree = tree(&format!("a{};", ".b".repeat(depth)));
        tree.nodes.iter().filter(|node| node.kind == "MemberExpression").count()
    });
    assert_eq!(read.unwrap().join().unwrap(), depth);
}
