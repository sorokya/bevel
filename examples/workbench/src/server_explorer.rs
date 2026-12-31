//! Bevel Workbench's Server Explorer: a fake database and machine tree, its toolbar, and the
//! Data Link Properties-style dialog that adds a connection.
//!
//! The model is original sample data. Expanding a table lists its columns, and double-clicking
//! one opens a read-only `Grid` document over a small fake result set.

use bevel::{
    Align, Bevel, Button, CheckBox, Column, ComboBox, ComboStyle, DockHost, DockPanel, DockSide,
    Edit, FormBuilder, FormId, Grid, GridColumn, Handle, ImageList, Label, ListBox, ListView,
    ModalResult, NodeId, PageControl, Panel, RadioButton, TabSheet, TreeNode, TreeView, Ui,
};

use crate::Msg;

/// A user action in the Server Explorer or its Data Link dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Select(Option<NodeId>),
    Activate,
    Refresh,
    StopRefresh,
    ConnectDatabase,
    ConnectServer,
    DataLink(DataLinkAction),
    DataLinkResult(ModalResult),
}

/// A user action in the Data Link Properties dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataLinkAction {
    Tab(usize),
    Provider(Option<usize>),
    Auth(bool),
    Attach(bool),
    Refresh,
    Test,
    Help,
}

/// One fake table: its columns and a handful of rows for the result grid.
#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// One database connection under Data Connections.
#[derive(Debug, Clone)]
pub struct Connection {
    pub file: String,
    pub server: String,
    pub database: String,
    pub provider: String,
    pub windows_auth: bool,
    pub user: String,
    pub tables: Vec<Table>,
    pub views: Vec<String>,
    pub procedures: Vec<String>,
}

/// One machine under Servers.
#[derive(Debug, Clone)]
pub struct Server {
    pub name: String,
}

/// The Server Explorer tree, its model and the optional Data Link dialog.
pub struct ServerExplorer {
    pub panel: Handle<DockPanel>,
    pub tree: Handle<TreeView<Msg>>,
    pub connections: Vec<Connection>,
    pub servers: Vec<Server>,
    pub refreshing: bool,
    pub data_link: Option<DataLinkDialog>,
}

impl ServerExplorer {
    /// Adds the Server Explorer to the left dock zone with its four-button toolbar.
    pub fn build(
        form: &mut FormBuilder<'_, Msg>,
        outer: Handle<DockHost<Msg>>,
        images: ImageList,
    ) -> Self {
        let (panel, body) = form.ui().dock_tool(
            outer,
            DockPanel::new("Server Explorer").id("server"),
            DockSide::Left,
            Panel::new().bevel_outer(Bevel::None),
        );
        form.add_to(
            body,
            bevel::ToolBar::new()
                .flat(true)
                .align(Align::Top)
                .with_images(images.clone())
                .button(
                    bevel::ToolButton::new("Refresh")
                        .image(crate::icon::LINK)
                        .hint("Refresh")
                        .on_click(Msg::Server(Event::Refresh)),
                )
                .button(
                    bevel::ToolButton::new("Stop Refresh")
                        .image(crate::icon::CANCEL_BUILD)
                        .hint("Stop Refresh")
                        .on_click(Msg::Server(Event::StopRefresh)),
                )
                .button(
                    bevel::ToolButton::new("Connect to Database")
                        .image(crate::icon::REFERENCE)
                        .hint("Connect to Database")
                        .on_click(Msg::Server(Event::ConnectDatabase)),
                )
                .button(
                    bevel::ToolButton::new("Connect to Server")
                        .image(crate::icon::SERVER)
                        .hint("Connect to Server")
                        .on_click(Msg::Server(Event::ConnectServer)),
                ),
        );
        let tree = form.add_to(
            body,
            TreeView::new()
                .with_images(images)
                .align(Align::Client)
                .on_change(|node| Msg::Server(Event::Select(node)))
                .on_activate(|_| Msg::Server(Event::Activate)),
        );
        let mut explorer = Self {
            panel,
            tree,
            connections: vec![default_connection()],
            servers: vec![Server {
                name: "BEVEL-DEV".to_owned(),
            }],
            refreshing: false,
            data_link: None,
        };
        explorer.populate(form.ui());
        explorer
    }

    /// Rebuilds the tree, keeping the nodes the user had expanded.
    pub fn populate(&mut self, ui: &mut Ui<Msg>) {
        let expanded: Vec<String> = ui[self.tree]
            .visible_nodes()
            .into_iter()
            .filter(|&node| ui[self.tree].is_expanded(node))
            .filter_map(|node| ui[self.tree].key(node).map(str::to_owned))
            .collect();
        ui[self.tree].clear();
        let connections = ui[self.tree].add_root(
            TreeNode::new("Data Connections")
                .key("connections")
                .image(crate::icon::REFERENCE),
        );
        for (index, connection) in self.connections.iter().enumerate() {
            let key = format!("conn:{index}");
            let node = ui[self.tree].add_child(
                connections,
                TreeNode::new(connection.file.clone())
                    .key(key)
                    .image(crate::icon::REFERENCE),
            );
            let Some(node) = node else { continue };
            for (group, label, image) in [
                ("tables", "Tables", crate::icon::FOLDER),
                ("views", "Views", crate::icon::FOLDER),
                ("procs", "Stored Procedures", crate::icon::FOLDER),
            ] {
                let group_key = format!("conn:{index}:{group}");
                let child =
                    ui[self.tree].add_child(node, TreeNode::new(label).key(group_key).image(image));
                let Some(child) = child else { continue };
                match group {
                    "tables" => {
                        for (table_index, table) in connection.tables.iter().enumerate() {
                            let table_key = format!("conn:{index}:table:{table_index}");
                            let Some(table_node) = ui[self.tree].add_child(
                                child,
                                TreeNode::new(table.name.clone())
                                    .key(table_key)
                                    .image(crate::icon::PROPERTIES)
                                    .has_children(true),
                            ) else {
                                continue;
                            };
                            for (column_index, column) in table.columns.iter().enumerate() {
                                ui[self.tree].add_child(
                                    table_node,
                                    TreeNode::new(column.clone())
                                        .key(format!(
                                            "conn:{index}:table:{table_index}:col:{column_index}"
                                        ))
                                        .image(crate::icon::PROPERTIES),
                                );
                            }
                        }
                    }
                    "views" => {
                        for (view_index, view) in connection.views.iter().enumerate() {
                            ui[self.tree].add_child(
                                child,
                                TreeNode::new(view.clone())
                                    .key(format!("conn:{index}:view:{view_index}"))
                                    .image(crate::icon::FOLDER),
                            );
                        }
                    }
                    _ => {
                        for (proc_index, procedure) in connection.procedures.iter().enumerate() {
                            ui[self.tree].add_child(
                                child,
                                TreeNode::new(procedure.clone())
                                    .key(format!("conn:{index}:proc:{proc_index}"))
                                    .image(crate::icon::TASK),
                            );
                        }
                    }
                }
            }
        }
        ui[self.tree].expand(connections);

        let servers = ui[self.tree].add_root(
            TreeNode::new("Servers")
                .key("servers")
                .image(crate::icon::SERVER),
        );
        for (index, server) in self.servers.iter().enumerate() {
            let Some(node) = ui[self.tree].add_child(
                servers,
                TreeNode::new(server.name.clone())
                    .key(format!("server:{index}"))
                    .image(crate::icon::SERVER),
            ) else {
                continue;
            };
            for (group, label, image) in [
                ("events", "Event Logs", crate::icon::TASK),
                ("queues", "Message Queues", crate::icon::OUTPUT),
                ("counters", "Performance Counters", crate::icon::CATEGORIZED),
                ("services", "Services", crate::icon::LINK),
            ] {
                ui[self.tree].add_child(
                    node,
                    TreeNode::new(label)
                        .key(format!("server:{index}:{group}"))
                        .image(image),
                );
            }
        }
        ui[self.tree].expand(servers);
        for key in expanded {
            if let Some(node) = ui[self.tree].find(&key) {
                ui[self.tree].expand(node);
            }
        }
    }

    /// The kind of node under a key, for the status bar.
    pub fn describe(&self, key: &str) -> &'static str {
        if key == "connections" {
            "Data Connections"
        } else if key == "servers" {
            "Servers"
        } else if key.contains(":table:") && key.contains(":col:") {
            "Column"
        } else if key.contains(":table:") {
            "Table"
        } else if key.contains(":view:") {
            "View"
        } else if key.contains(":proc:") {
            "Stored Procedure"
        } else if key.starts_with("conn:") {
            "Data Connection"
        } else if key.starts_with("server:") {
            "Server"
        } else {
            "Server Explorer item"
        }
    }

    /// The table a `conn:<n>:table:<m>` key names.
    pub fn table(&self, key: &str) -> Option<&Table> {
        let rest = key.strip_prefix("conn:")?;
        let mut parts = rest.split(':');
        let connection: usize = parts.next()?.parse().ok()?;
        if parts.next()? != "table" {
            return None;
        }
        let table: usize = parts.next()?.parse().ok()?;
        self.connections.get(connection)?.tables.get(table)
    }

    /// Adds the connection the Data Link dialog collected and selects it.
    pub fn connect_database(
        &mut self,
        ui: &mut Ui<Msg>,
        server: String,
        database: String,
        provider: String,
        windows_auth: bool,
        user: String,
    ) {
        let database = if database.trim().is_empty() {
            "BevelApp1".to_owned()
        } else {
            database.trim().to_owned()
        };
        let file = format!("{database}.mdf");
        let mut connection = default_connection();
        connection.file = file;
        connection.server = server;
        connection.database = database;
        connection.provider = provider;
        connection.windows_auth = windows_auth;
        connection.user = user;
        self.connections.push(connection);
        self.populate(ui);
        if let Some(node) = ui[self.tree].find(&format!("conn:{}", self.connections.len() - 1)) {
            ui[self.tree].set_selected(Some(node));
        }
    }

    /// Adds another machine to Servers.
    pub fn connect_server(&mut self, ui: &mut Ui<Msg>) {
        let name = format!("BEVEL-SRV{}", self.servers.len());
        self.servers.push(Server { name });
        self.populate(ui);
    }

    /// Opens the Data Link dialog, if it is not already open.
    pub fn open_data_link(&mut self, ui: &mut Ui<Msg>, owner: FormId) {
        if self.data_link.is_none() {
            self.data_link = Some(DataLinkDialog::show(ui, owner));
        }
    }
}

fn default_connection() -> Connection {
    let customers = Table {
        name: "Customers".to_owned(),
        columns: vec![
            "CustomerID".to_owned(),
            "CompanyName".to_owned(),
            "ContactName".to_owned(),
            "City".to_owned(),
        ],
        rows: vec![
            vec![
                "ALFKI".into(),
                "Alfreds Futterkiste".into(),
                "Maria Anders".into(),
                "Berlin".into(),
            ],
            vec![
                "ANATR".into(),
                "Ana Trujillo Emparedados".into(),
                "Ana Trujillo".into(),
                "México D.F.".into(),
            ],
            vec![
                "ANTON".into(),
                "Antonio Moreno Taquería".into(),
                "Antonio Moreno".into(),
                "México D.F.".into(),
            ],
            vec![
                "AROUT".into(),
                "Around the Horn".into(),
                "Thomas Hardy".into(),
                "London".into(),
            ],
        ],
    };
    let orders = Table {
        name: "Orders".to_owned(),
        columns: vec![
            "OrderID".to_owned(),
            "CustomerID".to_owned(),
            "OrderDate".to_owned(),
            "Freight".to_owned(),
        ],
        rows: vec![
            vec![
                "10248".into(),
                "VINET".into(),
                "1996-07-04".into(),
                "32.38".into(),
            ],
            vec![
                "10249".into(),
                "TOMSP".into(),
                "1996-07-05".into(),
                "11.61".into(),
            ],
            vec![
                "10250".into(),
                "HANAR".into(),
                "1996-07-08".into(),
                "65.83".into(),
            ],
        ],
    };
    let products = Table {
        name: "Products".to_owned(),
        columns: vec![
            "ProductID".to_owned(),
            "ProductName".to_owned(),
            "UnitPrice".to_owned(),
            "UnitsInStock".to_owned(),
        ],
        rows: vec![
            vec!["1".into(), "Chai".into(), "18.00".into(), "39".into()],
            vec!["2".into(), "Chang".into(), "19.00".into(), "17".into()],
            vec![
                "3".into(),
                "Aniseed Syrup".into(),
                "10.00".into(),
                "13".into(),
            ],
        ],
    };
    Connection {
        file: "BevelApp1.mdf".to_owned(),
        server: "BEVEL-DEV".to_owned(),
        database: "BevelApp1".to_owned(),
        provider: "Bevel SQL Provider".to_owned(),
        windows_auth: true,
        user: String::new(),
        tables: vec![customers, orders, products],
        views: vec!["vCustomers".to_owned(), "vOrders".to_owned()],
        procedures: vec!["spSelectCustomer".to_owned(), "spUpdateOrder".to_owned()],
    }
}

/// The providers the Provider page lists.
pub const PROVIDERS: [&str; 3] = [
    "Bevel SQL Provider",
    "Bevel File Provider",
    "Bevel ODBC Provider",
];

/// The fake Data Link Properties dialog.
pub struct DataLinkDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    #[allow(dead_code)]
    connection_sheet: Handle<TabSheet>,
    providers: Handle<ListBox<Msg>>,
    server: Handle<ComboBox<Msg>>,
    #[allow(dead_code)]
    refresh: Handle<Button<Msg>>,
    user: Handle<Edit<Msg>>,
    password: Handle<Edit<Msg>>,
    #[allow(dead_code)]
    blank_password: Handle<CheckBox<Msg>>,
    #[allow(dead_code)]
    save_password: Handle<CheckBox<Msg>>,
    database: Handle<ComboBox<Msg>>,
    integrated: Handle<RadioButton<Msg>>,
    specific: Handle<RadioButton<Msg>>,
    #[allow(dead_code)]
    database_radio: Handle<RadioButton<Msg>>,
    #[allow(dead_code)]
    attach_radio: Handle<RadioButton<Msg>>,
    #[allow(dead_code)]
    attach_name: Handle<Edit<Msg>>,
    #[allow(dead_code)]
    attach_file: Handle<Edit<Msg>>,
    #[allow(dead_code)]
    attach_browse: Handle<Button<Msg>>,
    #[allow(dead_code)]
    ok: Handle<Button<Msg>>,
    #[allow(dead_code)]
    cancel: Handle<Button<Msg>>,
    #[allow(dead_code)]
    help: Handle<Button<Msg>>,
    status: Handle<Label>,
    #[allow(dead_code)]
    advanced: Handle<ListView<Msg>>,
    #[allow(dead_code)]
    all: Handle<ListView<Msg>>,
    provider: usize,
    windows_auth: bool,
    attach: bool,
}

impl DataLinkDialog {
    /// Shows the modal dialog with Provider, Connection, Advanced and All pages.
    pub fn show(ui: &mut Ui<Msg>, owner: FormId) -> Self {
        let (border, top) = crate::find_files::fixed_frame(ui.theme());
        const CLIENT: (i32, i32) = (404, 404);
        let mut form = ui
            .form()
            .caption("Data Link Properties")
            .size(CLIENT.0 + 2 * border, CLIENT.1 + top + border)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(|result| Msg::Server(Event::DataLinkResult(result)));
        let pages = form.add(
            PageControl::new()
                .bounds(7, 7, 390, 360)
                .on_change(|page| Msg::Server(Event::DataLink(DataLinkAction::Tab(page)))),
        );
        let provider_sheet = form.add_to(pages, TabSheet::new("Provider"));
        form.add_to(
            provider_sheet,
            Label::new("Select the data you want to connect to:").bounds(10, 10, 340, 15),
        );
        let providers = form.add_to(
            provider_sheet,
            ListBox::new()
                .items(PROVIDERS)
                .bounds(10, 32, 360, 310)
                .on_change(|row| Msg::Server(Event::DataLink(DataLinkAction::Provider(row)))),
        );
        let connection_sheet = form.add_to(pages, TabSheet::new("Connection"));
        form.add_to(
            connection_sheet,
            Label::new("1. Select or enter a server name:").bounds(10, 8, 340, 15),
        );
        let server = form.add_to(
            connection_sheet,
            ComboBox::new()
                .style(ComboStyle::DropDown)
                .items(["BEVEL-DEV", "BEVEL-SRV1", "BEVEL-SRV2"])
                .with_selected(0)
                .bounds(10, 26, 260, 21),
        );
        let refresh = form.add_to(
            connection_sheet,
            Button::new("Refresh")
                .bounds(278, 25, 84, 23)
                .on_click(Msg::Server(Event::DataLink(DataLinkAction::Refresh))),
        );
        form.add_to(
            connection_sheet,
            Label::new("2. Enter information to log on to the server:").bounds(10, 56, 340, 15),
        );
        // The two log-on radios are their own group, so choosing one clears only its partner.
        let logon_group = form.add_to(
            connection_sheet,
            Panel::new()
                .bevel_outer(Bevel::None)
                .bounds(10, 76, 340, 37),
        );
        let integrated = form.add_to(
            logon_group,
            RadioButton::new("Use integrated security")
                .checked(true)
                .bounds(0, 0, 300, 17)
                .on_select(Msg::Server(Event::DataLink(DataLinkAction::Auth(true)))),
        );
        let specific = form.add_to(
            logon_group,
            RadioButton::new("Use a specific user name and password")
                .bounds(0, 20, 300, 17)
                .on_select(Msg::Server(Event::DataLink(DataLinkAction::Auth(false)))),
        );
        let blank_password = form.add_to(
            connection_sheet,
            CheckBox::new("Blank password").bounds(28, 116, 120, 17),
        );
        let save_password = form.add_to(
            connection_sheet,
            CheckBox::new("Allow saving password").bounds(156, 116, 170, 17),
        );
        form.add_to(
            connection_sheet,
            Label::new("User name:").bounds(28, 140, 70, 15),
        );
        let user = form.add_to(connection_sheet, Edit::new("").bounds(100, 138, 150, 21));
        form.add_to(
            connection_sheet,
            Label::new("Password:").bounds(28, 166, 70, 15),
        );
        let password = form.add_to(
            connection_sheet,
            Edit::new("").password('*').bounds(100, 164, 150, 21),
        );
        form.add_to(connection_sheet, Label::new("3.").bounds(10, 196, 16, 15));
        // The two database choices are a second independent group, with the attach row
        // aligned under the first radio's text.
        let database_group = form.add_to(
            connection_sheet,
            Panel::new()
                .bevel_outer(Bevel::None)
                .bounds(26, 196, 324, 61),
        );
        let database_radio = form.add_to(
            database_group,
            RadioButton::new("Select the database on the server:")
                .checked(true)
                .bounds(0, 0, 324, 17)
                .on_select(Msg::Server(Event::DataLink(DataLinkAction::Attach(false)))),
        );
        let database = form.add_to(
            connection_sheet,
            ComboBox::new()
                .style(ComboStyle::DropDown)
                .items(["BevelApp1", "BevelOrders", "BevelInventory"])
                .with_selected(0)
                .bounds(28, 214, 240, 21),
        );
        let attach_radio = form.add_to(
            database_group,
            RadioButton::new("Attach a database file as a database name:")
                .bounds(0, 44, 324, 17)
                .on_select(Msg::Server(Event::DataLink(DataLinkAction::Attach(true)))),
        );
        let attach_name = form.add_to(
            connection_sheet,
            Edit::new("BevelAttach").bounds(28, 258, 240, 21),
        );
        form.add_to(
            connection_sheet,
            Label::new("Using the filename:").bounds(28, 284, 92, 15),
        );
        let attach_file = form.add_to(connection_sheet, Edit::new("").bounds(120, 280, 148, 21));
        let attach_browse = form.add_to(
            connection_sheet,
            Button::new("...").bounds(270, 279, 30, 23),
        );
        form.add_to(
            connection_sheet,
            Button::new("Test Connection")
                .bounds(10, 310, 108, 23)
                .on_click(Msg::Server(Event::DataLink(DataLinkAction::Test))),
        );
        let status = form.add_to(connection_sheet, Label::new("").bounds(126, 315, 240, 15));
        let advanced_sheet = form.add_to(pages, TabSheet::new("Advanced"));
        let advanced = form.add_to(
            advanced_sheet,
            ListView::new()
                .row_select(true)
                .column(Column::new("Property").with_width(180))
                .column(Column::new("Value").with_width(180))
                .items([
                    bevel::ListItem::new("Network library").subitem("DBMSSOCN"),
                    bevel::ListItem::new("Connect timeout").subitem("15"),
                    bevel::ListItem::new("Application name").subitem("Bevel Workbench"),
                    bevel::ListItem::new("Locale identifier").subitem("1033"),
                ])
                .bounds(10, 10, 370, 320),
        );
        let all_sheet = form.add_to(pages, TabSheet::new("All"));
        let all = form.add_to(
            all_sheet,
            ListView::new()
                .row_select(true)
                .column(Column::new("Property").with_width(180))
                .column(Column::new("Value").with_width(180))
                .items([
                    bevel::ListItem::new("Data Source").subitem("BEVEL-DEV"),
                    bevel::ListItem::new("Initial Catalog").subitem("BevelApp1"),
                    bevel::ListItem::new("Integrated Security").subitem("SSPI"),
                    bevel::ListItem::new("Provider").subitem(PROVIDERS[0]),
                ])
                .bounds(10, 10, 370, 320),
        );
        // A fresh Data Link dialog opens on Connection, where the server and database are.
        form.ui()[pages].set_selected_index(1);
        form.ui()[user].set_enabled(false);
        form.ui()[password].set_enabled(false);
        form.ui()[blank_password].set_enabled(false);
        form.ui()[save_password].set_enabled(false);
        form.ui()[attach_name].set_enabled(false);
        form.ui()[attach_file].set_enabled(false);
        form.ui()[attach_browse].set_enabled(false);
        let ok_x = CLIENT.0 - 7 - 3 * 75 - 2 * 6;
        let ok = form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(ok_x, CLIENT.1 - 7 - 23, 75, 23),
        );
        let cancel = form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(ok_x + 81, CLIENT.1 - 7 - 23, 75, 23),
        );
        let help = form.add(
            Button::new("Help")
                .bounds(ok_x + 162, CLIENT.1 - 7 - 23, 75, 23)
                .on_click(Msg::Server(Event::DataLink(DataLinkAction::Help))),
        );
        let form = form.id();
        ui.focus(providers);
        Self {
            form,
            pages,
            connection_sheet,
            providers,
            server,
            refresh,
            user,
            password,
            blank_password,
            save_password,
            database,
            integrated,
            specific,
            database_radio,
            attach_radio,
            attach_name,
            attach_file,
            attach_browse,
            ok,
            cancel,
            help,
            status,
            advanced,
            all,
            provider: 0,
            windows_auth: true,
            attach: false,
        }
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    #[allow(dead_code)]
    pub fn pages(&self) -> Handle<PageControl<Msg>> {
        self.pages
    }

    #[allow(dead_code)]
    pub fn connection_sheet(&self) -> Handle<TabSheet> {
        self.connection_sheet
    }

    #[allow(dead_code)]
    pub fn server_combo(&self) -> Handle<ComboBox<Msg>> {
        self.server
    }

    #[allow(dead_code)]
    pub fn refresh_button(&self) -> Handle<Button<Msg>> {
        self.refresh
    }

    #[allow(dead_code)]
    pub fn integrated_radio(&self) -> Handle<RadioButton<Msg>> {
        self.integrated
    }

    #[allow(dead_code)]
    pub fn specific_radio(&self) -> Handle<RadioButton<Msg>> {
        self.specific
    }

    #[allow(dead_code)]
    pub fn user_edit(&self) -> Handle<Edit<Msg>> {
        self.user
    }

    #[allow(dead_code)]
    pub fn password_edit(&self) -> Handle<Edit<Msg>> {
        self.password
    }

    #[allow(dead_code)]
    pub fn blank_password_box(&self) -> Handle<CheckBox<Msg>> {
        self.blank_password
    }

    #[allow(dead_code)]
    pub fn save_password_box(&self) -> Handle<CheckBox<Msg>> {
        self.save_password
    }

    #[allow(dead_code)]
    pub fn database_combo(&self) -> Handle<ComboBox<Msg>> {
        self.database
    }

    #[allow(dead_code)]
    pub fn database_radio(&self) -> Handle<RadioButton<Msg>> {
        self.database_radio
    }

    #[allow(dead_code)]
    pub fn attach_radio(&self) -> Handle<RadioButton<Msg>> {
        self.attach_radio
    }

    #[allow(dead_code)]
    pub fn attach_name_edit(&self) -> Handle<Edit<Msg>> {
        self.attach_name
    }

    #[allow(dead_code)]
    pub fn attach_file_edit(&self) -> Handle<Edit<Msg>> {
        self.attach_file
    }

    #[allow(dead_code)]
    pub fn attach_browse_button(&self) -> Handle<Button<Msg>> {
        self.attach_browse
    }

    #[allow(dead_code)]
    pub fn buttons(&self) -> [Handle<Button<Msg>>; 3] {
        [self.ok, self.cancel, self.help]
    }

    #[allow(dead_code)]
    pub fn advanced_list(&self) -> Handle<ListView<Msg>> {
        self.advanced
    }

    #[allow(dead_code)]
    pub fn all_list(&self) -> Handle<ListView<Msg>> {
        self.all
    }

    pub fn provider(&self) -> &'static str {
        PROVIDERS[self.provider.min(PROVIDERS.len() - 1)]
    }

    pub fn windows_auth(&self) -> bool {
        self.windows_auth
    }

    pub fn server(&self, ui: &Ui<Msg>) -> String {
        ui[self.server].text().to_owned()
    }

    pub fn user(&self, ui: &Ui<Msg>) -> String {
        ui[self.user].text().to_owned()
    }

    pub fn database(&self, ui: &Ui<Msg>) -> String {
        ui[self.database].text().to_owned()
    }

    /// Handles a page switch, provider choice, authentication radio or Test Connection.
    pub fn handle(&mut self, action: DataLinkAction, ui: &mut Ui<Msg>) {
        match action {
            DataLinkAction::Tab(page) => {
                ui[self.pages].set_selected_index(page);
            }
            DataLinkAction::Provider(row) => {
                if let Some(row) = row {
                    self.provider = row.min(PROVIDERS.len() - 1);
                    ui[self.providers].set_selected(Some(self.provider));
                }
            }
            DataLinkAction::Auth(windows) => {
                self.windows_auth = windows;
                ui[self.integrated].set_checked(windows);
                ui[self.specific].set_checked(!windows);
                ui[self.user].set_enabled(!windows);
                ui[self.password].set_enabled(!windows);
                ui[self.blank_password].set_enabled(!windows);
                ui[self.save_password].set_enabled(!windows);
            }
            DataLinkAction::Attach(attach) => {
                self.attach = attach;
                ui[self.database_radio].set_checked(!attach);
                ui[self.attach_radio].set_checked(attach);
                ui[self.database].set_enabled(!attach);
                ui[self.attach_name].set_enabled(attach);
                ui[self.attach_file].set_enabled(attach);
                ui[self.attach_browse].set_enabled(attach);
            }
            DataLinkAction::Refresh => {
                ui[self.status].set_caption("Server list refreshed.");
            }
            DataLinkAction::Test => {
                let server = ui[self.server].text().trim().to_owned();
                let database = ui[self.database].text().trim().to_owned();
                if server.is_empty() {
                    ui[self.status].set_caption("Enter a server name.");
                } else {
                    ui[self.status]
                        .set_caption(format!("Test connection succeeded: {server}/{database}."));
                }
            }
            DataLinkAction::Help => {
                ui[self.status].set_caption("Choose a provider, server and database.");
            }
        }
    }
}

/// A column list for one fake table, used by the result document.
pub fn grid_columns(table: &Table) -> Vec<GridColumn> {
    table
        .columns
        .iter()
        .map(|column| GridColumn::new(column.clone()).with_width(140).read_only())
        .collect()
}

/// A read-only Grid filled with the table's fake rows.
pub fn table_grid(table: &Table) -> Grid<Msg> {
    let mut grid = Grid::new().row_select(true);
    for column in grid_columns(table) {
        grid = grid.column(column);
    }
    grid
}
