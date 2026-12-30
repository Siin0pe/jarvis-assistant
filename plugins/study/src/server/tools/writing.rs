//! The schemas of the two writers, with an example of a call each: a small
//! model fills a structure it has seen far more reliably than one it has only
//! read about.

use jarvis_protocol::Lang;
use rmcp::model::Tool;

use crate::document::Format;
use crate::exercises::MAX_EXERCISES;

use super::names::{WRITE_EXERCISES, WRITE_SHEET};

/// What the sheet's description says.
const SHEET: &str = concat!(
    "Write a revision sheet of the course you read. The plugin lays it out itself: a title, ",
    "a box of key points, the sections with their points, definitions and code, a box ",
    "of pitfalls and a summary. You only fill the fields: never write Markdown, HTML or layout. ",
    "Write it beside the course: the course's folder, the course's name followed by ' - ' and ",
    "\"revision sheet\" in the user's language, and the format's extension. 'format' is \"pdf\" unless the user asks for Word (\"docx\"), ",
    "Markdown (\"md\") or a web page (\"html\"). The file opens once written. Text between ",
    "backticks is shown as code. Put the course's page of each section in 'pages'. A file at ",
    "'path' is replaced; the user is asked first. To change a Word sheet afterwards, ",
    "docx.edit_file on that path. Example: ",
    r#"{"path": "C:\\Cours\\TP Pointeurs - fiche.pdf", "format": "pdf", "language": "fr", "title": "Les pointeurs en C", "#,
    r#""course": "TP Pointeurs", "keyPoints": ["Un pointeur contient une adresse."], "#,
    r#""sections": [{"heading": "Déclarer un pointeur", "points": ["`int *p;` déclare un "#,
    r#"pointeur vers un int."], "definitions": [{"term": "Adresse", "meaning": "La place d'une "#,
    r#"variable en mémoire."}], "examples": [{"code": "int x = 42;\nint *p = &x;", "#,
    r#""codeLanguage": "c", "caption": "p pointe sur x."}], "pages": "page 2"}], "#,
    r#""pitfalls": ["Déréférencer un pointeur non initialisé."], "summary": "Un pointeur est une "#,
    r#"adresse typée."}"#
);

/// What the exercises' description says.
const EXERCISES: &str = concat!(
    "Write exercises on the course you read and their correction, as two separate files laid ",
    "out by the plugin: the exercises grouped by level, then the correction beside them, named ",
    "after them with a short suffix in the document's language. Each exercise comes from the course: a statement ",
    "the user can do without the correction, its level (\"easy\": a direct question on the ",
    "course, \"medium\": two notions together, \"hard\": a problem to solve), its worked answer ",
    "and the course's page. Give 3 to 6 exercises of mixed levels unless the user asks ",
    "otherwise. You only fill the fields: never write Markdown, HTML or layout. Write them ",
    "beside the course, named after it followed by ' - ' and \"exercises\" in the user's language. 'format' is \"pdf\" unless ",
    "the user asks for \"docx\", \"md\" or \"html\". The exercises open once written. A file ",
    "at 'path' is replaced; the user is asked first. The correction replaces no file: when its ",
    "file already exists, nothing is written, so give another name. Example: ",
    r#"{"path": "C:\\Cours\\TP Pointeurs - exercices.pdf", "language": "fr", "title": "Les pointeurs en C", "#,
    r#""course": "TP Pointeurs", "exercises": [{"level": "easy", "statement": "Que vaut `*p` "#,
    r#"après ce code ?", "code": "int x = 3;\nint *p = &x;", "codeLanguage": "c", "#,
    r#""answer": "3 : p pointe sur x.", "pages": "page 2"}, {"level": "hard", "statement": "#,
    r#""Écris une fonction qui échange deux entiers.", "codeLanguage": "c", "answer": "On "#,
    r#"passe les adresses des deux entiers.", "answerCode": "void echanger(int *a, int *b) {\n"#,
    r#"    int t = *a;\n    *a = *b;\n    *b = t;\n}", "pages": "page 4"}]}"#
);

/// The schema of `study.write_sheet`.
pub(super) fn write_sheet() -> Tool {
    let list = |description: &str| {
        serde_json::json!({
            "type": "array",
            "items": { "type": "string" },
            "description": description
        })
    };
    Tool::new(
        WRITE_SHEET,
        SHEET,
        rmcp::object!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "The file to write, beside the course, ending in the format's extension."
                },
                "format": format(),
                "open": open(),
                "language": language(),
                "title": { "type": "string", "description": "The sheet's title." },
                "course": { "type": "string", "description": "The course's name." },
                "keyPoints": list("What to remember, one short sentence each."),
                "sections": {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "type": "object",
                        "properties": {
                            "heading": { "type": "string", "description": "The section's heading." },
                            "text": { "type": "string", "description": "One or two sentences that introduce it." },
                            "points": list("Its points, one short sentence each."),
                            "definitions": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "term": { "type": "string" },
                                        "meaning": { "type": "string" }
                                    },
                                    "required": ["term", "meaning"],
                                    "additionalProperties": false
                                }
                            },
                            "examples": {
                                "type": "array",
                                "items": example()
                            },
                            "pages": { "type": "string", "description": "The course's pages: \"page 3\"." }
                        },
                        "required": ["heading"],
                        "additionalProperties": false
                    }
                },
                "pitfalls": list("The mistakes to avoid, one short sentence each."),
                "summary": { "type": "string", "description": "The sheet in two or three sentences." }
            },
            "required": ["path", "language", "title", "sections"],
            "additionalProperties": false
        }),
    )
}

/// The schema of `study.write_exercises`.
pub(super) fn write_exercises() -> Tool {
    Tool::new(
        WRITE_EXERCISES,
        EXERCISES,
        rmcp::object!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "The exercises' file, beside the course, ending in the format's extension."
                },
                "format": format(),
                "open": open(),
                "language": language(),
                "title": { "type": "string", "description": "The exercises' title." },
                "course": { "type": "string", "description": "The course's name." },
                "exercises": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_EXERCISES,
                    "items": {
                        "type": "object",
                        "properties": {
                            "level": { "type": "string", "enum": ["easy", "medium", "hard"] },
                            "statement": { "type": "string", "description": "What to do, from the course." },
                            "code": { "type": "string", "description": "Code the statement gives." },
                            "codeLanguage": { "type": "string", "description": "The language of both codes: \"c\", \"python\"." },
                            "answer": { "type": "string", "description": "The worked answer." },
                            "answerCode": { "type": "string", "description": "The answer's code." },
                            "pages": { "type": "string", "description": "The course's pages: \"page 3\"." }
                        },
                        "required": ["level", "statement", "answer"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["path", "language", "title", "exercises"],
            "additionalProperties": false
        }),
    )
}

/// The format property.
fn format() -> serde_json::Value {
    serde_json::json!({
        "type": "string",
        "enum": Format::ALL.map(Format::name),
        "default": Format::default().name(),
        "description": "pdf unless the user asks for another format."
    })
}

/// The open property.
fn open() -> serde_json::Value {
    serde_json::json!({
        "type": "boolean",
        "default": true,
        "description": "Open the file once written; false only when the user says not to."
    })
}

/// The language property.
fn language() -> serde_json::Value {
    serde_json::json!({
        "type": "string",
        "enum": Lang::ALL.map(|lang| lang.code()),
        "description": "The language of the text the plugin adds: the user's."
    })
}

/// A code example's schema.
fn example() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "code": { "type": "string", "description": "The code, its lines as written." },
            "codeLanguage": { "type": "string", "description": "Its language: \"c\", \"python\", \"sql\"." },
            "caption": { "type": "string", "description": "What it shows, in one sentence." }
        },
        "required": ["code"],
        "additionalProperties": false
    })
}

#[cfg(test)]
mod tests {
    use super::{EXERCISES, Format, SHEET};
    use crate::exercises::ExercisesArgs;
    use crate::sheet::SheetArgs;

    /// The example of a call that ends a description.
    fn example_of(description: &str) -> &str {
        description
            .split_once("Example: ")
            .expect("the description ends with an example")
            .1
    }

    #[test]
    fn the_sheet_s_example_is_a_valid_call() {
        let args: SheetArgs = serde_json::from_str(example_of(SHEET)).expect("the example parses");
        assert_eq!(args.format, Format::Pdf);
        let document = args.document().expect("the example is a valid sheet");
        assert_eq!(document.title, "Les pointeurs en C");
    }

    #[test]
    fn the_exercises_example_is_a_valid_call() {
        let args: ExercisesArgs =
            serde_json::from_str(example_of(EXERCISES)).expect("the example parses");
        args.documents().expect("the example is a valid pair");
    }
}
