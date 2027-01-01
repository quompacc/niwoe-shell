//! A minimal DOM for html5ever: nodes in a vector, referenced by index.
//!
//! No reference counting and no recursion anywhere, so deep or huge trees
//! cost memory but never stack. Only what the parser needs is implemented.

use std::borrow::Cow;
use std::cell::RefCell;

use html5ever::interface::{ElemName, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::{Attribute, LocalName, Namespace, QualName};

pub(super) type Id = usize;

/// More on one element are not kept; each is compared with all before it.
const MOST_ATTRS: usize = 256;

pub(super) enum Data {
    /// The document, or the content of a `<template>`.
    Document,
    Element {
        name: QualName,
        attrs: Vec<Attribute>,
        template_contents: Option<Id>,
        integration_point: bool,
    },
    Text(StrTendril),
    /// Comments, doctypes, processing instructions: never written out.
    Other,
}

pub(super) struct Node {
    pub(super) parent: Option<Id>,
    pub(super) children: Vec<Id>,
    pub(super) data: Data,
}

pub(super) struct Dom {
    nodes: RefCell<Vec<Node>>,
}

impl Dom {
    pub(super) fn new() -> Self {
        Dom {
            nodes: RefCell::new(vec![Node {
                parent: None,
                children: Vec::new(),
                data: Data::Document,
            }]),
        }
    }

    pub(super) fn into_nodes(self) -> Vec<Node> {
        self.nodes.into_inner()
    }

    fn push(&self, data: Data) -> Id {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Node {
            parent: None,
            children: Vec::new(),
            data,
        });
        nodes.len() - 1
    }

    fn detach(nodes: &mut [Node], id: Id) {
        if let Some(parent) = nodes[id].parent.take() {
            let children = &mut nodes[parent].children;
            if let Some(at) = children.iter().rposition(|&c| c == id) {
                children.remove(at);
            }
        }
    }

    /// Inserts a node or text into `parent` at `index`, merging text with a
    /// text node right before it.
    fn insert(&self, parent: Id, index: usize, child: NodeOrText<Id>) {
        let child = match child {
            NodeOrText::AppendNode(id) => id,
            NodeOrText::AppendText(text) => {
                {
                    let mut nodes = self.nodes.borrow_mut();
                    let before = index.checked_sub(1);
                    let before = before.and_then(|i| nodes[parent].children.get(i)).copied();
                    if let Some(Data::Text(there)) = before.map(|i| &mut nodes[i].data) {
                        there.push_tendril(&text);
                        return;
                    }
                }
                self.push(Data::Text(text))
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        Self::detach(&mut nodes, child);
        let index = index.min(nodes[parent].children.len());
        nodes[parent].children.insert(index, child);
        nodes[child].parent = Some(parent);
    }
}

/// An element name handed to the parser.
#[derive(Debug)]
pub(super) struct Name(QualName);

impl ElemName for Name {
    fn ns(&self) -> &Namespace {
        &self.0.ns
    }

    fn local_name(&self) -> &LocalName {
        &self.0.local
    }
}

impl TreeSink for Dom {
    type Handle = Id;
    type Output = Self;
    type ElemName<'a> = Name;

    fn finish(self) -> Self {
        self
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> Id {
        0
    }

    fn elem_name<'a>(&'a self, target: &'a Id) -> Name {
        match &self.nodes.borrow()[*target].data {
            Data::Element { name, .. } => Name(name.clone()),
            // The parser asks only for elements.
            _ => Name(QualName::new(None, html5ever::ns!(), LocalName::from(""))),
        }
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Id {
        let template_contents = flags.template.then(|| self.push(Data::Document));
        self.push(Data::Element {
            name,
            attrs,
            template_contents,
            integration_point: flags.mathml_annotation_xml_integration_point,
        })
    }

    fn create_comment(&self, _text: StrTendril) -> Id {
        self.push(Data::Other)
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Id {
        self.push(Data::Other)
    }

    fn append(&self, parent: &Id, child: NodeOrText<Id>) {
        let end = self.nodes.borrow()[*parent].children.len();
        self.insert(*parent, end, child);
    }

    fn append_based_on_parent_node(&self, element: &Id, prev_element: &Id, child: NodeOrText<Id>) {
        if self.nodes.borrow()[*element].parent.is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {
        let doctype = self.push(Data::Other);
        self.append(&0, NodeOrText::AppendNode(doctype));
    }

    fn get_template_contents(&self, target: &Id) -> Id {
        match &self.nodes.borrow()[*target].data {
            Data::Element {
                template_contents: Some(contents),
                ..
            } => *contents,
            // Not a template: give the parser the element itself.
            _ => *target,
        }
    }

    fn same_node(&self, x: &Id, y: &Id) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    // Searched from the end: what stands in the wrong place in a table goes
    // before it, piece by piece, and the table is the last of its parent.
    fn append_before_sibling(&self, sibling: &Id, child: NodeOrText<Id>) {
        let place = {
            let nodes = self.nodes.borrow();
            nodes[*sibling].parent.map(|parent| {
                let index = nodes[parent]
                    .children
                    .iter()
                    .rposition(|c| c == sibling)
                    .unwrap_or(0);
                (parent, index)
            })
        };
        if let Some((parent, index)) = place {
            // Moving a node that sits before the sibling shifts the index.
            let moved = match &child {
                NodeOrText::AppendNode(id) => Some(*id),
                NodeOrText::AppendText(_) => None,
            };
            let near = |id: &Id| self.nodes.borrow()[*id].parent == Some(parent);
            if let Some(id) = moved.filter(near) {
                let mut nodes = self.nodes.borrow_mut();
                Self::detach(&mut nodes, id);
                let index = nodes[parent]
                    .children
                    .iter()
                    .rposition(|c| c == sibling)
                    .unwrap_or(0);
                nodes[parent].children.insert(index, id);
                nodes[id].parent = Some(parent);
                return;
            }
            self.insert(parent, index, child);
        }
    }

    fn add_attrs_if_missing(&self, target: &Id, attrs: Vec<Attribute>) {
        if let Data::Element {
            attrs: existing, ..
        } = &mut self.nodes.borrow_mut()[*target].data
        {
            for attr in attrs {
                if existing.len() < MOST_ATTRS && !existing.iter().any(|a| a.name == attr.name) {
                    existing.push(attr);
                }
            }
        }
    }

    fn remove_from_parent(&self, target: &Id) {
        Self::detach(&mut self.nodes.borrow_mut(), *target);
    }

    fn reparent_children(&self, node: &Id, new_parent: &Id) {
        let mut nodes = self.nodes.borrow_mut();
        let children = std::mem::take(&mut nodes[*node].children);
        for &child in &children {
            nodes[child].parent = Some(*new_parent);
        }
        nodes[*new_parent].children.extend(children);
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &Id) -> bool {
        matches!(
            self.nodes.borrow()[*handle].data,
            Data::Element {
                integration_point: true,
                ..
            }
        )
    }
}
