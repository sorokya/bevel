//! Bevel Workbench's File → New → Project/File dialogs: the VS.NET 2002 two-pane shape
//! with original project-type and template names, 32×32 and 16×16 template glyphs, Name and
//! Location fields, the "Project will be created at …" line and a More/Less section.
//!
//! Measurements and the details derived from archived screenshots are recorded in
//! `README.md` and `docs/milestones/M6.md`.

use bevel::{
    Align, Anchors, Button, CheckBox, Column, Edit, FormId, Handle, Label, ListItem, ListView,
    ListViewStyle, ModalResult, NodeId, ToolBar, ToolButton, TreeView, Ui,
};

use crate::{
    Msg,
    glyphs::{icon, template},
};

/// Which dialog this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Project,
    File,
}

/// What a template creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKind {
    WindowsApp,
    ClassLibrary,
    ConsoleApp,
    EmptyProject,
    ControlLibrary,
    WebApp,
    Service,
    Setup,
    Class,
    Interface,
    TextFile,
    XmlFile,
    HtmlPage,
    WindowsForm,
    UserControl,
    DataSet,
}

#[derive(Debug, Clone, Copy)]
pub struct Template {
    pub name: &'static str,
    pub description: &'static str,
    pub kind: TemplateKind,
    pub image: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Category {
    pub name: &'static str,
    pub templates: &'static [Template],
}

const fn tpl(
    name: &'static str,
    description: &'static str,
    kind: TemplateKind,
    image: usize,
) -> Template {
    Template {
        name,
        description,
        kind,
        image,
    }
}

const PROJECT_CATEGORIES: &[Category] = &[
    Category {
        name: "C# Projects",
        templates: &[
            tpl(
                "Windows Application",
                "A project for creating an application with a Windows user interface",
                TemplateKind::WindowsApp,
                template::WINDOWS_APP,
            ),
            tpl(
                "Class Library",
                "A project for creating a class library",
                TemplateKind::ClassLibrary,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "Console Application",
                "A project for creating a command-line application",
                TemplateKind::ConsoleApp,
                template::CONSOLE,
            ),
            tpl(
                "Windows Control Library",
                "A project for creating controls for Windows Forms",
                TemplateKind::ControlLibrary,
                template::CONTROL_LIBRARY,
            ),
            tpl(
                "ASP.NET Web Application",
                "A project for creating an ASP.NET web application",
                TemplateKind::WebApp,
                template::WEB_APP,
            ),
            tpl(
                "Windows Service",
                "A project for creating a Windows service",
                TemplateKind::Service,
                template::SERVICE,
            ),
            tpl(
                "Empty Project",
                "An empty project for creating any kind of application",
                TemplateKind::EmptyProject,
                template::EMPTY,
            ),
        ],
    },
    Category {
        name: "Basic Projects",
        templates: &[
            tpl(
                "Windows Application",
                "A project for creating an application with a Windows user interface",
                TemplateKind::WindowsApp,
                template::WINDOWS_APP,
            ),
            tpl(
                "Class Library",
                "A project for creating a class library",
                TemplateKind::ClassLibrary,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "Console Application",
                "A project for creating a command-line application",
                TemplateKind::ConsoleApp,
                template::CONSOLE,
            ),
            tpl(
                "Empty Project",
                "An empty project for creating any kind of application",
                TemplateKind::EmptyProject,
                template::EMPTY,
            ),
        ],
    },
    Category {
        name: "C++ Projects",
        templates: &[
            tpl(
                "Windows Application",
                "A project for creating an application with a Windows user interface",
                TemplateKind::WindowsApp,
                template::WINDOWS_APP,
            ),
            tpl(
                "Class Library",
                "A project for creating a native class library",
                TemplateKind::ClassLibrary,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "Console Application",
                "A project for creating a console application",
                TemplateKind::ConsoleApp,
                template::CONSOLE,
            ),
            tpl(
                "Empty Project",
                "An empty project for creating any kind of application",
                TemplateKind::EmptyProject,
                template::EMPTY,
            ),
        ],
    },
    Category {
        name: "Setup and Deployment Projects",
        templates: &[
            tpl(
                "Setup Project",
                "A project for building a Windows Installer package",
                TemplateKind::Setup,
                template::SETUP,
            ),
            tpl(
                "Merge Module Project",
                "A project for building a reusable installer component",
                TemplateKind::Setup,
                template::SETUP,
            ),
            tpl(
                "Empty Setup Project",
                "An empty deployment project",
                TemplateKind::EmptyProject,
                template::EMPTY,
            ),
        ],
    },
    Category {
        name: "Other Projects",
        templates: &[
            tpl(
                "Empty Project",
                "An empty project for creating any kind of application",
                TemplateKind::EmptyProject,
                template::EMPTY,
            ),
            tpl(
                "Windows Service",
                "A project for creating a Windows service",
                TemplateKind::Service,
                template::SERVICE,
            ),
        ],
    },
];

const FILE_CATEGORIES: &[Category] = &[
    Category {
        name: "General",
        templates: &[
            tpl(
                "Text File",
                "A blank text file",
                TemplateKind::TextFile,
                template::EMPTY,
            ),
            tpl(
                "XML File",
                "An XML document",
                TemplateKind::XmlFile,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "HTML Page",
                "An HTML page",
                TemplateKind::HtmlPage,
                template::WEB_APP,
            ),
            tpl(
                "Class",
                "A C# class",
                TemplateKind::Class,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "Interface",
                "A C# interface",
                TemplateKind::Interface,
                template::CLASS_LIBRARY,
            ),
        ],
    },
    Category {
        name: "C# Files",
        templates: &[
            tpl(
                "Class",
                "A C# class",
                TemplateKind::Class,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "Interface",
                "A C# interface",
                TemplateKind::Interface,
                template::CLASS_LIBRARY,
            ),
            tpl(
                "Windows Form",
                "A Windows Forms form",
                TemplateKind::WindowsForm,
                template::WINDOWS_APP,
            ),
            tpl(
                "User Control",
                "A reusable Windows Forms control",
                TemplateKind::UserControl,
                template::CONTROL_LIBRARY,
            ),
            tpl(
                "Data Set",
                "A typed data set",
                TemplateKind::DataSet,
                template::EMPTY,
            ),
        ],
    },
    Category {
        name: "Web",
        templates: &[
            tpl(
                "HTML Page",
                "An HTML page",
                TemplateKind::HtmlPage,
                template::WEB_APP,
            ),
            tpl(
                "Style Sheet",
                "A cascading style sheet",
                TemplateKind::TextFile,
                template::EMPTY,
            ),
            tpl(
                "Script File",
                "A client script file",
                TemplateKind::TextFile,
                template::EMPTY,
            ),
        ],
    },
    Category {
        name: "Data",
        templates: &[
            tpl(
                "Data Set",
                "A typed data set",
                TemplateKind::DataSet,
                template::EMPTY,
            ),
            tpl(
                "XML Schema",
                "An XML schema",
                TemplateKind::XmlFile,
                template::CLASS_LIBRARY,
            ),
        ],
    },
];

pub fn categories(mode: Mode) -> &'static [Category] {
    match mode {
        Mode::Project => PROJECT_CATEGORIES,
        Mode::File => FILE_CATEGORIES,
    }
}

/// The action messages the dialog sends back to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewProjectAction {
    Category(Option<NodeId>),
    Template(Option<usize>),
    Style(ListViewStyle),
    NameChanged,
    LocationChanged,
    More,
    Browse,
}

pub struct NewProjectDialog {
    pub mode: Mode,
    pub form: FormId,
    pub types: Handle<TreeView<Msg>>,
    pub templates: Handle<ListView<Msg>>,
    pub description: Handle<Label>,
    pub name: Option<Handle<Edit<Msg>>>,
    pub location: Option<Handle<Edit<Msg>>>,
    pub path: Option<Handle<Label>>,
    pub more: Option<Handle<Button<Msg>>>,
    pub extra_dir: Option<Handle<CheckBox<Msg>>>,
    pub extra_name: Option<Handle<Edit<Msg>>>,
    pub toolbar: Handle<ToolBar<Msg>>,
    pub category: usize,
    pub selected: Option<usize>,
    pub style: ListViewStyle,
    pub more_open: bool,
    pub location_text: String,
}

impl NewProjectDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, mode: Mode) -> Self {
        let (large, small) = crate::glyphs::template_images();
        let images = crate::glyphs::images();
        let height = if mode == Mode::Project { 420 } else { 300 };
        let list_bottom = if mode == Mode::Project { 230 } else { 190 };
        let list_height = list_bottom - 22;
        let mut form = ui
            .form()
            .caption(match mode {
                Mode::Project => "New Project",
                Mode::File => "New File",
            })
            .size(542, if mode == Mode::Project { 446 } else { 326 })
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(Msg::NewItemResult);
        form.add(
            Label::new(if mode == Mode::Project {
                "Project &Types:"
            } else {
                "Cate&gories:"
            })
            .bounds(10, 6, 90, 13),
        );
        let types = form.add(
            TreeView::new()
                .with_images(images)
                .bounds(10, 22, 168, list_height)
                .on_change(|node| Msg::NewItemAction(NewProjectAction::Category(node))),
        );
        let categories = categories(mode);
        let mut first = None;
        for (index, category) in categories.iter().enumerate() {
            let node = form.ui()[types].add_root(
                bevel::TreeNode::new(category.name)
                    .key(format!("cat:{index}"))
                    .image(icon::FOLDER),
            );
            first.get_or_insert(node);
        }
        if let Some(first) = first {
            form.ui()[types].set_selected(Some(first));
        }

        form.add(Label::new("&Templates:").bounds(190, 6, 70, 13));
        let toolbar = form.add(
            ToolBar::new()
                .align(Align::None)
                .transparent(true)
                .with_images(crate::glyphs::images())
                .button_size(24, 22)
                .bounds(466, 2, 58, 22)
                .button(
                    ToolButton::check("Large Icons")
                        .image(icon::VIEW_LARGE)
                        .grouped(true)
                        .down(true)
                        .hint("Large Icons")
                        .on_click_with(|| {
                            Msg::NewItemAction(NewProjectAction::Style(ListViewStyle::LargeIcon))
                        }),
                )
                .button(
                    ToolButton::check("Small Icons")
                        .image(icon::VIEW_SMALL)
                        .grouped(true)
                        .hint("Small Icons")
                        .on_click_with(|| {
                            Msg::NewItemAction(NewProjectAction::Style(ListViewStyle::SmallIcon))
                        }),
                ),
        );
        let templates = form.add(
            ListView::new()
                .with_style(ListViewStyle::LargeIcon)
                .with_images(large)
                .small_images(small)
                .column(Column::new("Name").with_width(150))
                .column(Column::new("Description").with_width(200))
                .bounds(190, 22, 334, list_height)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .hide_selection(false)
                .on_change(|row| Msg::NewItemAction(NewProjectAction::Template(row)))
                .on_activate(|_| Msg::NewItemResult(bevel::ModalResult::Ok)),
        );
        let description = form.add(Label::new("").word_wrap(true).auto_size(false).bounds(
            190,
            list_bottom + 6,
            334,
            30,
        ));

        let mut name = None;
        let mut location = None;
        let mut path = None;
        let mut more = None;
        let mut extra_dir = None;
        let mut extra_name = None;
        let location_text = String::from("C:\\Projects");
        if mode == Mode::Project {
            form.add(Label::new("&Name:").bounds(10, 274, 40, 13));
            name = Some(
                form.add(
                    Edit::new("WindowsApplication1")
                        .bounds(56, 270, 200, 21)
                        .on_change(|_| Msg::NewItemAction(NewProjectAction::NameChanged)),
                ),
            );
            form.add(Label::new("&Location:").bounds(10, 302, 54, 13));
            location = Some(
                form.add(
                    Edit::new(location_text.as_str())
                        .bounds(70, 298, 306, 21)
                        .on_change(|_| Msg::NewItemAction(NewProjectAction::LocationChanged)),
                ),
            );
            form.add(
                Button::new("&Browse...")
                    .bounds(382, 298, 80, 23)
                    .on_click(Msg::NewItemAction(NewProjectAction::Browse)),
            );
            path = Some(
                form.add(
                    Label::new("Project will be created at C:\\Projects\\WindowsApplication1")
                        .bounds(10, 326, 420, 13),
                ),
            );
            more = Some(
                form.add(
                    Button::new("&More")
                        .bounds(10, 346, 75, 23)
                        .on_click(Msg::NewItemAction(NewProjectAction::More)),
                ),
            );
            extra_dir = Some(
                form.add(
                    CheckBox::new("&Create directory for Solution")
                        .checked(true)
                        .bounds(112, 350, 180, 17),
                ),
            );
            extra_name = Some(
                form.add(
                    Edit::new("WindowsApplication1")
                        .bounds(300, 346, 160, 21)
                        .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
                ),
            );
            if let Some(handle) = extra_dir
                && let Some(check) = form.ui().get(handle)
            {
                check.set_visible(false);
            }
            if let Some(handle) = extra_name
                && let Some(edit) = form.ui().get(handle)
            {
                edit.set_visible(false);
            }
        }

        let button_y = height - 30;
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(293, button_y, 75, 23),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(374, button_y, 75, 23),
        );
        form.add(
            Button::new("&Help")
                .bounds(455, button_y, 75, 23)
                .on_click(Msg::Status("New Project Help")),
        );

        let form = form.id();
        let mut dialog = Self {
            mode,
            form,
            types,
            templates,
            description,
            name,
            location,
            path,
            more,
            extra_dir,
            extra_name,
            toolbar,
            category: 0,
            selected: None,
            style: ListViewStyle::LargeIcon,
            more_open: false,
            location_text,
        };
        if let Some(template) = categories
            .first()
            .and_then(|category| category.templates.first())
        {
            ui[description].set_caption(template.description);
        }
        dialog.set_category(0, ui);
        ui.focus(templates);
        dialog
    }

    pub fn selected_template(&self) -> Option<Template> {
        let row = self.selected?;
        categories(self.mode)
            .get(self.category)?
            .templates
            .get(row)
            .copied()
    }

    pub fn name_text(&self, ui: &Ui<Msg>) -> String {
        if self.mode == Mode::Project {
            self.name
                .map(|handle| ui[handle].text().to_owned())
                .unwrap_or_default()
        } else {
            self.selected_template()
                .map(|template| template.name.replace(' ', ""))
                .unwrap_or_else(|| "NewFile".to_owned())
        }
    }

    pub fn location_text(&self, ui: &Ui<Msg>) -> String {
        if self.mode == Mode::Project {
            self.location
                .map(|handle| ui[handle].text().to_owned())
                .unwrap_or_else(|| self.location_text.clone())
        } else {
            self.location_text.clone()
        }
    }

    fn set_category(&mut self, index: usize, ui: &mut Ui<Msg>) {
        let categories = categories(self.mode);
        let Some(category) = categories.get(index) else {
            return;
        };
        self.category = index;
        self.selected = Some(0);
        let items: Vec<ListItem> = category
            .templates
            .iter()
            .map(|template| {
                ListItem::new(template.name)
                    .subitem(template.description)
                    .image(template.image)
            })
            .collect();
        ui[self.templates].set_items(items);
        ui[self.templates].set_selected(Some(0));
        if let Some(template) = category.templates.first() {
            ui[self.description].set_caption(template.description);
        }
    }

    pub fn handle(&mut self, action: NewProjectAction, ui: &mut Ui<Msg>) {
        match action {
            NewProjectAction::Category(node) => {
                let index = node
                    .and_then(|node| ui[self.types].key(node))
                    .and_then(|key| key.strip_prefix("cat:"))
                    .and_then(|index| index.parse::<usize>().ok());
                if let Some(index) = index {
                    self.set_category(index, ui);
                }
            }
            NewProjectAction::Template(row) => {
                self.selected = row;
                if let Some(template) = self.selected_template() {
                    ui[self.description].set_caption(template.description);
                }
            }
            NewProjectAction::Style(style) => {
                self.style = style;
                ui[self.templates].set_style(style);
                ui[self.toolbar].set_down(0, style == ListViewStyle::LargeIcon);
                ui[self.toolbar].set_down(1, style == ListViewStyle::SmallIcon);
                ui.focus(self.templates);
            }
            NewProjectAction::NameChanged | NewProjectAction::LocationChanged => {
                if self.mode == Mode::Project
                    && let (Some(name), Some(location), Some(path)) =
                        (self.name, self.location, self.path)
                {
                    let name = ui[name].text().to_owned();
                    let location = ui[location].text().to_owned();
                    ui[path].set_caption(format!("Project will be created at {location}\\{name}"));
                }
            }
            NewProjectAction::More => {
                self.more_open = !self.more_open;
                if let Some(more) = self.more {
                    ui[more].set_caption(if self.more_open { "&Less" } else { "&More" });
                }
                if self.mode == Mode::Project {
                    if let Some(dir) = self.extra_dir {
                        ui[dir].set_visible(self.more_open);
                    }
                    if let Some(name) = self.extra_name {
                        ui[name].set_visible(self.more_open);
                    }
                }
            }
            NewProjectAction::Browse => {}
        }
    }
}

/// The default source files a template creates, with the file that opens first.
pub fn default_files(template: Template, name: &str) -> Vec<(String, String, bool)> {
    let form = "Form1.cs";
    let class = match name {
        "" => "Class1".to_owned(),
        name => name.to_owned(),
    };
    let windows_form = format!(
        "using System;\r\nusing System.Windows.Forms;\r\n\r\nnamespace {name}\r\n{{\r\n    public class Form1 : Form\r\n    {{\r\n        public Form1()\r\n        {{\r\n            Text = \"Form1\";\r\n        }}\r\n    }}\r\n}}\r\n"
    );
    let class_source = format!(
        "using System;\r\n\r\nnamespace {name}\r\n{{\r\n    public class {class}\r\n    {{\r\n        public {class}()\r\n        {{\r\n        }}\r\n    }}\r\n}}\r\n"
    );
    let console_source = format!(
        "using System;\r\n\r\nnamespace {name}\r\n{{\r\n    class Program\r\n    {{\r\n        static void Main(string[] args)\r\n        {{\r\n            Console.WriteLine(\"Hello, world\");\r\n        }}\r\n    }}\r\n}}\r\n"
    );
    let assembly = format!(
        "using System.Reflection;\r\n\r\n[assembly: AssemblyTitle(\"{name}\")]\r\n[assembly: AssemblyVersion(\"1.0.0.0\")]\r\n"
    );
    let (main_name, main_source) = match template.kind {
        TemplateKind::WindowsApp | TemplateKind::ControlLibrary | TemplateKind::WebApp => {
            (form.to_owned(), windows_form.clone())
        }
        TemplateKind::ConsoleApp => ("Program.cs".to_owned(), console_source),
        TemplateKind::ClassLibrary => ("Class1.cs".to_owned(), class_source),
        TemplateKind::Service => ("Service1.cs".to_owned(), class_source),
        TemplateKind::Setup => (
            "Setup1.vdproj".to_owned(),
            "Deployment Project\r\n".to_owned(),
        ),
        TemplateKind::EmptyProject => ("AssemblyInfo.cs".to_owned(), assembly.clone()),
        TemplateKind::Class => (format!("{class}.cs"), class_source),
        TemplateKind::Interface => (
            format!("{class}.cs"),
            format!(
                "namespace {name}\r\n{{\r\n    public interface I{class}\r\n    {{\r\n    }}\r\n}}\r\n"
            ),
        ),
        TemplateKind::TextFile => ("TextFile1.txt".to_owned(), String::new()),
        TemplateKind::XmlFile => (
            "XmlFile1.xml".to_owned(),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<root />\r\n".to_owned(),
        ),
        TemplateKind::HtmlPage => (
            "HtmlPage1.htm".to_owned(),
            "<html>\r\n<body>\r\n</body>\r\n</html>\r\n".to_owned(),
        ),
        TemplateKind::WindowsForm => (form.to_owned(), windows_form),
        TemplateKind::UserControl => (
            "UserControl1.cs".to_owned(),
            class_source.replace("class ", "class UserControl1 : UserControl // "),
        ),
        TemplateKind::DataSet => (
            "DataSet1.xsd".to_owned(),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<xs:schema />\r\n".to_owned(),
        ),
    };
    let mut files = vec![(main_name, main_source, true)];
    if matches!(
        template.kind,
        TemplateKind::WindowsApp
            | TemplateKind::ClassLibrary
            | TemplateKind::ConsoleApp
            | TemplateKind::ControlLibrary
            | TemplateKind::WebApp
            | TemplateKind::Service
    ) {
        files.push(("AssemblyInfo.cs".to_owned(), assembly, false));
    }
    files
}
