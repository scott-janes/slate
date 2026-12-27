//! Templates (see "Templates" in `docs/space-format/templates.md`): the built-ins
//! shared by every Space, a Space's own in `templates/`, and creating a
//! Page from one.

use std::collections::BTreeMap;

use jiff::civil::Date;

use crate::format::Document;
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;

const FOLDER: &str = "templates";

/// A new Space template's text ("Making a template" in the format doc).
const NEW_TEMPLATE: &str = "---\ntype: template\ncreated: \"{{date}}\"\n---\n# {{title}}\n\n";

/// The built-in templates, in the order they are listed.
const BUILT_INS: [(&str, &str); 8] = [
    ("Plan", include_str!("../templates/plan.md")),
    ("Grill round", include_str!("../templates/grill-round.md")),
    ("Spec", include_str!("../templates/spec.md")),
    ("Ticket", include_str!("../templates/ticket.md")),
    ("Review", include_str!("../templates/review.md")),
    ("Retro", include_str!("../templates/retro.md")),
    ("Handoff", include_str!("../templates/handoff.md")),
    ("ADR", include_str!("../templates/adr.md")),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateSource {
    BuiltIn,
    /// A Page in the Space's `templates/` folder.
    Space,
}

/// A template a Space offers.
#[derive(Debug, Clone)]
pub struct Template {
    name: String,
    source: TemplateSource,
    path: Option<String>,
    document: Document,
}

impl Template {
    /// The name to create it by (compared ignoring case). A Space template
    /// that overrides a built-in keeps the built-in's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn source(&self) -> TemplateSource {
        self.source
    }

    /// The template Page's path, for a Space template.
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// The `type:` of Pages made from it.
    pub fn page_type(&self) -> Option<&str> {
        self.document.value("page_type")
    }

    pub fn text(&self) -> &str {
        self.document.as_str()
    }
}

/// What to create: the template's name, the new Page's title and project,
/// any other placeholder values, and where (a `.md` path, or a folder to put
/// `<title>.md` in; the Inbox when `None`).
#[derive(Debug, Clone, Default)]
pub struct NewPage {
    pub template: String,
    pub title: String,
    pub project: Option<String>,
    pub values: BTreeMap<String, String>,
    pub path: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("no template `{name}` in Space `{space}`; the templates are: {}", known.join(", "))]
    Unknown {
        name: String,
        space: String,
        known: Vec<String>,
    },
    #[error("`{page}` already exists in Space `{space}`; give another title or `path`")]
    Exists { space: String, page: String },
    #[error("the title is empty; give the new Page a title")]
    NoTitle,
    #[error("the name is empty; give the new template a name")]
    NoName,
    #[error("can't list the templates of Space `{space}`: {source}")]
    List {
        space: String,
        source: std::io::Error,
    },
}

impl Space {
    /// The built-in templates in order, each replaced by a Space template
    /// with the same name, then the Space's other templates by name.
    pub fn templates(&self) -> Result<Vec<Template>, TemplateError> {
        let mut own = self.own_templates()?;
        let mut templates: Vec<Template> = BUILT_INS
            .iter()
            .map(
                |(name, text)| match own.iter().position(|t| t.name.eq_ignore_ascii_case(name)) {
                    Some(i) => Template {
                        name: name.to_string(),
                        ..own.remove(i)
                    },
                    None => Template {
                        name: name.to_string(),
                        source: TemplateSource::BuiltIn,
                        path: None,
                        document: Document::parse(*text),
                    },
                },
            )
            .collect();
        templates.extend(own);
        Ok(templates)
    }

    /// Creates a Page from a template: its frontmatter with `type:` set to
    /// the template's `page_type` (or removed), and `{{title}}`, `{{date}}`,
    /// `{{project}}` and the caller's other values filled. Never replaces an
    /// existing Page.
    pub fn create_from_template(
        &self,
        new: &NewPage,
        today: Date,
        by: Author,
    ) -> Result<Written, TemplateError> {
        let title = new.title.trim();
        if title.is_empty() {
            return Err(TemplateError::NoTitle);
        }
        let templates = self.templates()?;
        let template = templates
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(new.template.trim()))
            .ok_or_else(|| TemplateError::Unknown {
                name: new.template.clone(),
                space: self.name().to_string(),
                known: templates.iter().map(|t| t.name.clone()).collect(),
            })?;

        let mut doc = template.document.clone();
        match template.page_type().map(str::to_string) {
            Some(page_type) => {
                doc.set("type", &page_type);
                doc.remove("page_type");
            }
            None => doc.remove("type"),
        }
        let mut values = new.values.clone();
        values.insert("title".to_string(), title.to_string());
        values.insert("date".to_string(), today.to_string());
        values.insert(
            "project".to_string(),
            new.project.clone().unwrap_or_default(),
        );
        let text = fill(doc.as_str(), &values);

        let file_name = format!("{}.md", file_name(title));
        let path = match new.path.as_deref().map(|p| p.trim_end_matches('/')) {
            Some(path) if path.ends_with(".md") => path.to_string(),
            Some(folder) if !folder.is_empty() => format!("{folder}/{file_name}"),
            _ => format!("{}/{file_name}", self.inbox()),
        };
        let path = self.locate(&path)?;
        if self.path().join(path.as_str()).exists() {
            return Err(TemplateError::Exists {
                space: self.name().to_string(),
                page: path.as_str().to_string(),
            });
        }
        Ok(self.write(path.as_str(), &text, by)?)
    }

    /// Makes a new Space template, `templates/<name>.md`, with
    /// `type: template` and a starter body (see "Making a template" in the
    /// format doc). Never replaces an existing Page.
    pub fn create_template(&self, name: &str, by: Author) -> Result<Written, TemplateError> {
        let name = file_name(name);
        if name.is_empty() {
            return Err(TemplateError::NoName);
        }
        let path = self.locate(&format!("{FOLDER}/{name}.md"))?;
        if self.path().join(path.as_str()).exists() {
            return Err(TemplateError::Exists {
                space: self.name().to_string(),
                page: path.as_str().to_string(),
            });
        }
        Ok(self.write(path.as_str(), NEW_TEMPLATE, by)?)
    }

    /// The Space's Inbox folder: `inbox`, or `Inbox` when only that exists.
    /// Compared by exact name, since macOS folders ignore case.
    pub fn inbox(&self) -> &'static str {
        let names: Vec<String> = std::fs::read_dir(self.path())
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect();
        let has = |name: &str| names.iter().any(|n| n == name);
        if has("Inbox") && !has("inbox") {
            "Inbox"
        } else {
            "inbox"
        }
    }

    /// Pages directly in `templates/` with `type: template`, by name.
    fn own_templates(&self) -> Result<Vec<Template>, TemplateError> {
        let folder = self.path().join(FOLDER);
        if !folder.is_dir() {
            return Ok(Vec::new());
        }
        let paths = self
            .page_paths(FOLDER)
            .map_err(|source| TemplateError::List {
                space: self.name().to_string(),
                source,
            })?;
        let mut templates: Vec<Template> = paths
            .into_iter()
            .filter(|p| !p[FOLDER.len() + 1..].contains('/'))
            .filter_map(|path| {
                let page = self.read(&path).ok()?;
                if page.document().value("type") != Some("template") {
                    return None;
                }
                Some(Template {
                    name: page.name()[FOLDER.len() + 1..].to_string(),
                    source: TemplateSource::Space,
                    document: page.document().clone(),
                    path: Some(path),
                })
            })
            .collect();
        templates.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(templates)
    }
}

/// Replaces each `{{name}}` that has a value; others stay as they are.
fn fill(text: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("}}").map(|end| (&after[..end], end)) {
            Some((name, end)) if values.contains_key(name.trim()) => {
                out.push_str(&values[name.trim()]);
                rest = &after[end + 2..];
            }
            _ => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A title as a file name: `/` and `\` become `-`, leading dots go.
pub(crate) fn file_name(title: &str) -> String {
    title
        .replace(['/', '\\'], "-")
        .trim_start_matches('.')
        .trim()
        .to_string()
}
