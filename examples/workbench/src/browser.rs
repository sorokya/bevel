//! The Object Browser's hand-written catalogue.
//!
//! These are original type and member descriptions for the demo, not a reflection of the
//! real framework: the names a 2002 .NET IDE would show, with summaries written for this
//! project. Three assemblies are enough to exercise the tree, the member list and the
//! description pane.

/// One member of a catalogued type.
pub struct Member {
    pub name: &'static str,
    /// The declaration line shown in bold in the description pane.
    pub signature: &'static str,
    /// The member's type, or return type.
    pub type_name: &'static str,
    pub kind: &'static str,
    pub access: &'static str,
    pub summary: &'static str,
}

/// One type and its members.
pub struct Type {
    pub name: &'static str,
    pub full_name: &'static str,
    pub signature: &'static str,
    pub summary: &'static str,
    pub members: &'static [Member],
}

/// One assembly (or the demo's project, shown as an assembly).
pub struct Assembly {
    pub name: &'static str,
    pub types: &'static [&'static Type],
}

const FORM1: Type = Type {
    name: "Form1",
    full_name: "BevelApp1.Form1",
    signature: "public class Form1 : System.Windows.Forms.Form",
    summary: "The demo window. Its designer code creates the button, label, text box and check box, and its event handlers update them.",
    members: &[
        Member {
            name: "button1_Click",
            signature: "private void button1_Click(object sender, EventArgs e)",
            type_name: "void",
            kind: "Method",
            access: "Private",
            summary: "Shows a message box when the button is pressed.",
        },
        Member {
            name: "checkBox1_CheckedChanged",
            signature: "private void checkBox1_CheckedChanged(object sender, EventArgs e)",
            type_name: "void",
            kind: "Method",
            access: "Private",
            summary: "Copies the check box state into the label's text.",
        },
        Member {
            name: "InitializeComponent",
            signature: "private void InitializeComponent()",
            type_name: "void",
            kind: "Method",
            access: "Private",
            summary: "Creates and lays out the form's controls. The designer regenerates it.",
        },
        Member {
            name: "button1",
            signature: "private Button button1;",
            type_name: "Button",
            kind: "Field",
            access: "Private",
            summary: "The form's push button.",
        },
        Member {
            name: "label1",
            signature: "private Label label1;",
            type_name: "Label",
            kind: "Field",
            access: "Private",
            summary: "The caption that follows the check box.",
        },
        Member {
            name: "textBox1",
            signature: "private TextBox textBox1;",
            type_name: "TextBox",
            kind: "Field",
            access: "Private",
            summary: "The form's single-line text field.",
        },
        Member {
            name: "checkBox1",
            signature: "private CheckBox checkBox1;",
            type_name: "CheckBox",
            kind: "Field",
            access: "Private",
            summary: "The two-state check box.",
        },
    ],
};

const OBJECT: Type = Type {
    name: "Object",
    full_name: "System.Object",
    signature: "public class Object",
    summary: "The root of the type hierarchy. Every managed type derives from it.",
    members: &[
        Member {
            name: "Equals",
            signature: "public virtual bool Equals(object obj)",
            type_name: "bool",
            kind: "Method",
            access: "Public",
            summary: "Determines whether two objects are equal.",
        },
        Member {
            name: "GetHashCode",
            signature: "public virtual int GetHashCode()",
            type_name: "int",
            kind: "Method",
            access: "Public",
            summary: "Returns a hash code for the object.",
        },
        Member {
            name: "ToString",
            signature: "public virtual string ToString()",
            type_name: "string",
            kind: "Method",
            access: "Public",
            summary: "Returns a short text representation of the object.",
        },
    ],
};

const STRING: Type = Type {
    name: "String",
    full_name: "System.String",
    signature: "public sealed class String : IComparable, IEnumerable",
    summary: "An immutable sequence of characters. The demo uses it for captions and event text.",
    members: &[
        Member {
            name: "Empty",
            signature: "public static readonly string Empty;",
            type_name: "string",
            kind: "Field",
            access: "Public",
            summary: "The zero-length string.",
        },
        Member {
            name: "Length",
            signature: "public int Length { get; }",
            type_name: "int",
            kind: "Property",
            access: "Public",
            summary: "The number of characters in the string.",
        },
        Member {
            name: "Concat",
            signature: "public static string Concat(string a, string b)",
            type_name: "string",
            kind: "Method",
            access: "Public",
            summary: "Joins two strings end to end.",
        },
    ],
};

const EVENT_ARGS: Type = Type {
    name: "EventArgs",
    full_name: "System.EventArgs",
    signature: "public class EventArgs",
    summary: "The base class for data passed to an event handler.",
    members: &[Member {
        name: "Empty",
        signature: "public static readonly EventArgs Empty;",
        type_name: "EventArgs",
        kind: "Field",
        access: "Public",
        summary: "An EventArgs with no data, used by events that carry nothing.",
    }],
};

const CONTROL: Type = Type {
    name: "Control",
    full_name: "System.Windows.Forms.Control",
    signature: "public class Control : Component",
    summary: "A visual object with a window handle, bounds and events.",
    members: &[
        Member {
            name: "Name",
            signature: "public string Name { get; set; }",
            type_name: "string",
            kind: "Property",
            access: "Public",
            summary: "The name used in code to refer to the control.",
        },
        Member {
            name: "Text",
            signature: "public virtual string Text { get; set; }",
            type_name: "string",
            kind: "Property",
            access: "Public",
            summary: "The text shown by the control.",
        },
        Member {
            name: "Click",
            signature: "public event EventHandler Click;",
            type_name: "EventHandler",
            kind: "Event",
            access: "Public",
            summary: "Raised when the user clicks the control.",
        },
    ],
};

const FORM: Type = Type {
    name: "Form",
    full_name: "System.Windows.Forms.Form",
    signature: "public class Form : ContainerControl",
    summary: "A top-level window. Form1 derives from it.",
    members: &[
        Member {
            name: "ClientSize",
            signature: "public Size ClientSize { get; set; }",
            type_name: "Size",
            kind: "Property",
            access: "Public",
            summary: "The size of the form's client area.",
        },
        Member {
            name: "Controls",
            signature: "public Control.ControlCollection Controls { get; }",
            type_name: "Control.ControlCollection",
            kind: "Property",
            access: "Public",
            summary: "The controls contained by the form.",
        },
        Member {
            name: "Load",
            signature: "public event EventHandler Load;",
            type_name: "EventHandler",
            kind: "Event",
            access: "Public",
            summary: "Raised before the form is first shown.",
        },
    ],
};

const BUTTON: Type = Type {
    name: "Button",
    full_name: "System.Windows.Forms.Button",
    signature: "public class Button : ButtonBase",
    summary: "A push button. The demo's button1 is one.",
    members: &[
        Member {
            name: "Enabled",
            signature: "public bool Enabled { get; set; }",
            type_name: "bool",
            kind: "Property",
            access: "Public",
            summary: "Whether the button responds to input.",
        },
        Member {
            name: "PerformClick",
            signature: "public void PerformClick()",
            type_name: "void",
            kind: "Method",
            access: "Public",
            summary: "Raises the Click event as a user click would.",
        },
    ],
};

const LABEL: Type = Type {
    name: "Label",
    full_name: "System.Windows.Forms.Label",
    signature: "public class Label : Control",
    summary: "A text caption that does not take the focus.",
    members: &[Member {
        name: "AutoSize",
        signature: "public bool AutoSize { get; set; }",
        type_name: "bool",
        kind: "Property",
        access: "Public",
        summary: "Whether the label sizes itself to its text.",
    }],
};

const TEXT_BOX: Type = Type {
    name: "TextBox",
    full_name: "System.Windows.Forms.TextBox",
    signature: "public class TextBox : TextBoxBase",
    summary: "An editable single-line or multiline text field.",
    members: &[Member {
        name: "Multiline",
        signature: "public bool Multiline { get; set; }",
        type_name: "bool",
        kind: "Property",
        access: "Public",
        summary: "Whether the field accepts more than one line.",
    }],
};

const CHECK_BOX: Type = Type {
    name: "CheckBox",
    full_name: "System.Windows.Forms.CheckBox",
    signature: "public class CheckBox : ButtonBase",
    summary: "A two-state control with a check mark.",
    members: &[Member {
        name: "Checked",
        signature: "public bool Checked { get; set; }",
        type_name: "bool",
        kind: "Property",
        access: "Public",
        summary: "Whether the box is checked.",
    }],
};

const MESSAGE_BOX: Type = Type {
    name: "MessageBox",
    full_name: "System.Windows.Forms.MessageBox",
    signature: "public class MessageBox",
    summary: "Shows a small modal message window.",
    members: &[Member {
        name: "Show",
        signature: "public static DialogResult Show(string text)",
        type_name: "DialogResult",
        kind: "Method",
        access: "Public",
        summary: "Shows a message box with an OK button and returns the result.",
    }],
};

const BEVEL_TYPES: &[&Type] = &[&FORM1];
const SYSTEM_TYPES: &[&Type] = &[&OBJECT, &STRING, &EVENT_ARGS];
const WINFORMS_TYPES: &[&Type] = &[
    &CONTROL,
    &FORM,
    &BUTTON,
    &LABEL,
    &TEXT_BOX,
    &CHECK_BOX,
    &MESSAGE_BOX,
];

/// The three assemblies, in tree order.
pub const ASSEMBLIES: &[Assembly] = &[
    Assembly {
        name: "BevelApp1",
        types: BEVEL_TYPES,
    },
    Assembly {
        name: "System",
        types: SYSTEM_TYPES,
    },
    Assembly {
        name: "System.Windows.Forms",
        types: WINFORMS_TYPES,
    },
];

/// A match from Find Symbol.
#[derive(Clone)]
pub struct Hit {
    pub assembly: &'static str,
    pub container: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub signature: &'static str,
    pub summary: &'static str,
}

fn word_matches(text: &str, query: &str, match_case: bool, whole_word: bool) -> bool {
    let (text, query) = if match_case {
        (text.to_owned(), query.to_owned())
    } else {
        (text.to_lowercase(), query.to_lowercase())
    };
    if whole_word {
        return text == query;
    }
    text.contains(&query)
}

/// Searches types and members. `scope` is 0 for Active Project, 1 for Selected Components and
/// anything else for All Components.
pub fn find_symbols(query: &str, scope: usize, match_case: bool, whole_word: bool) -> Vec<Hit> {
    let mut hits = Vec::new();
    for assembly in ASSEMBLIES {
        if scope == 0 && assembly.name != "BevelApp1" {
            continue;
        }
        for ty in assembly.types {
            if word_matches(ty.name, query, match_case, whole_word) {
                hits.push(Hit {
                    assembly: assembly.name,
                    container: assembly.name,
                    name: ty.name,
                    kind: "Class",
                    signature: ty.signature,
                    summary: ty.summary,
                });
            }
            for member in ty.members {
                if word_matches(member.name, query, match_case, whole_word) {
                    hits.push(Hit {
                        assembly: assembly.name,
                        container: ty.name,
                        name: member.name,
                        kind: member.kind,
                        signature: member.signature,
                        summary: member.summary,
                    });
                }
            }
        }
    }
    hits
}
