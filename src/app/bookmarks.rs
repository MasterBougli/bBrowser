//! Bookmarks: the bar, its menus, the editor and the bookmarks page.

use super::*;

// Icons.folder and Icons.globe in app.slint, for native menus.
pub(super) const FOLDER_GLYPH: &str = "M 3.5 6.5 A 1.5 1.5 0 0 1 5 5 L 9.5 5 L 11.5 7 L 19 7 A 1.5 1.5 0 0 1 20.5 8.5 L 20.5 17.5 A 1.5 1.5 0 0 1 19 19 L 5 19 A 1.5 1.5 0 0 1 3.5 17.5 Z";

pub(super) const GLOBE_GLYPH: &str = "M 3.5 12 A 8.5 8.5 0 1 0 20.5 12 A 8.5 8.5 0 1 0 3.5 12 M 3.5 12 L 20.5 12 M 12 3.5 A 5 8.5 0 0 0 12 20.5 A 5 8.5 0 0 0 12 3.5";

/// What a bookmark menu's icons are drawn with, at the menu's pixel size.
pub(super) struct MenuIcons<'a> {
    pub(super) favicons: &'a mut FaviconCache,
    pub(super) px: u32,
    pub(super) folder: Option<platform::MenuIcon>,
    pub(super) globe: Option<platform::MenuIcon>,
}

/// Menu items for bookmark-folder entries, subfolders as submenus, each with its icon like on the
/// bookmarks bar. Item ids are bookmark index + 1.
pub(super) fn bookmark_menu_items(bookmarks: &Bookmarks, icons: &mut MenuIcons, entries: Vec<FolderEntry>) -> Vec<MenuItem> {
    entries
        .into_iter()
        .map(|entry| match entry {
            FolderEntry::Bookmark(i) => {
                let b = &bookmarks.items()[i];
                let icon = icons.favicons.get(&b.url).and_then(|img| favicon::menu_icon(&img, icons.px));
                MenuItem::entry(i as u32 + 1, b.title.replace('&', "&&")).with_icon(icon.or_else(|| icons.globe.clone()))
            }
            FolderEntry::Folder(sub, name) => MenuItem::Submenu {
                label: name.replace('&', "&&"),
                items: bookmark_menu_items(bookmarks, icons, bookmarks.folder_entries(&sub)),
                icon: icons.folder.clone(),
            },
        })
        .collect()
}

impl App {
    pub(super) fn refresh_bookmarks(&mut self) {
        let entries: Vec<(String, String, String)> =
            self.bookmarks.items().iter().map(|b| (b.title.clone(), b.url.clone(), b.folder.clone())).collect();
        let items: Vec<LinkData> = entries
            .into_iter()
            .map(|(title, url, folder)| LinkData {
                title: title.into(),
                detail: folder.into(),
                favicon: self.favicons.get(&url).unwrap_or_default(),
                url: url.into(),
            })
            .collect();
        let bar: Vec<BarItemData> = self
            .bar_entries()
            .into_iter()
            .map(|entry| match entry {
                FolderEntry::Bookmark(i) => BarItemData {
                    title: items[i].title.clone(),
                    url: items[i].url.clone(),
                    favicon: items[i].favicon.clone(),
                    index: i as i32,
                    folder: false,
                },
                FolderEntry::Folder(path, name) => {
                    BarItemData { title: name.into(), url: path.into(), favicon: Image::default(), index: -1, folder: true }
                }
            })
            .collect();
        self.models.bookmarks.set_vec(items);
        self.models.bar.set_vec(bar);
        let other = self.bookmarks.folder_entries("").iter().any(|e| matches!(e, FolderEntry::Folder(p, _) if p == OTHER_FOLDER));
        self.ui.set_other_folder(if other { OTHER_FOLDER.into() } else { SharedString::new() });
    }

    /// The bookmarks bar's chips in order: the top level, minus 其他書籤, which has its own place
    /// at the bar's right end.
    pub(super) fn bar_entries(&self) -> Vec<FolderEntry> {
        let mut entries = self.bookmarks.folder_entries("");
        entries.retain(|e| !matches!(e, FolderEntry::Folder(path, _) if path == OTHER_FOLDER));
        entries
    }

    pub(super) fn bookmark_menu(&mut self, idx: usize) {
        let Some(url) = self.bookmarks.items().get(idx).map(|b| b.url.clone()) else { return };
        let menu = vec![
            MenuItem::entry(1, tr!("open")),
            MenuItem::entry(2, tr!("open_new_tab")),
            MenuItem::Separator,
            MenuItem::entry(3, tr!("edit")),
            MenuItem::entry(4, tr!("remove")),
            MenuItem::Separator,
            MenuItem::entry(5, tr!("sort_bookmarks_bar_by_name")),
        ];
        match platform::popup_menu(&menu) {
            1 => self.open_url(url),
            2 => self.handle_ui(UiEvent::OpenUrlNewTab(url)),
            3 => self.open_bookmark_editor(idx),
            4 => self.handle_ui(UiEvent::RemoveBookmark(idx)),
            5 => self.sort_bookmarks(""),
            _ => {}
        }
    }

    /// A bookmarks-bar folder's right-click menu.
    pub(super) fn bookmark_folder_context_menu(&mut self, path: &str) {
        let name = path.rsplit('/').next().unwrap_or(path);
        let menu = vec![MenuItem::entry(1, tr!("sort_by_name", name = name)), MenuItem::entry(2, tr!("sort_bookmarks_bar_by_name"))];
        match platform::popup_menu(&menu) {
            1 => self.sort_bookmarks(path),
            2 => self.sort_bookmarks(""),
            _ => {}
        }
    }

    pub(super) fn sort_bookmarks(&mut self, folder: &str) {
        self.bookmarks.sort_by_name(folder);
        self.bookmarks.save_if_dirty();
        self.refresh_bookmarks();
    }

    /// Moves a bookmarks-bar chip into the gap `to` (0 = before the first chip). 其他書籤 is not
    /// on the bar's list but keeps its own place among the top-level entries.
    pub(super) fn move_bar_item(&mut self, from: usize, to: usize) {
        let mut bar = self.bar_entries();
        if from >= bar.len() || to > bar.len() || to == from || to == from + 1 {
            return;
        }
        let entry = bar.remove(from);
        bar.insert(if to > from { to - 1 } else { to }, entry);
        let mut bar = bar.into_iter();
        let order: Vec<FolderEntry> = self
            .bookmarks
            .folder_entries("")
            .into_iter()
            .map(|e| match e {
                FolderEntry::Folder(ref path, _) if path == OTHER_FOLDER => e,
                _ => bar.next().unwrap_or(e),
            })
            .collect();
        self.bookmarks.reorder("", &order);
        self.bookmarks.save_if_dirty();
        self.refresh_bookmarks();
    }

    /// Edits a bookmark in a small window over the page, where the bookmarks bar asked for it,
    /// instead of leaving the page for the bookmarks page.
    pub(super) fn open_bookmark_editor(&mut self, idx: usize) {
        let (Some(hwnd), Some(b)) = (self.hwnd, self.bookmarks.items().get(idx)) else { return };
        let (title, url, folder) = (b.title.clone(), b.url.clone(), b.folder.clone());
        if self.bookmark_editor.is_none() {
            let editor = match BookmarkEditor::new() {
                Ok(editor) => editor,
                Err(e) => {
                    log!("cannot create the bookmark editor: {e}");
                    return;
                }
            };
            set_texts(&editor.global::<T>(), i18n::text);
            let action = |a: EditorAction| move || post(Event::Ui(UiEvent::BookmarkEditor(a)));
            editor.on_save(action(EditorAction::Save));
            editor.on_cancel(action(EditorAction::Cancel));
            editor.on_remove(action(EditorAction::Remove));
            editor.window().on_close_requested(|| {
                post(Event::Ui(UiEvent::BookmarkEditor(EditorAction::Cancel)));
                slint::CloseRequestResponse::KeepWindowShown
            });
            self.bookmark_editor = Some(editor);
        }
        let Some(editor) = &self.bookmark_editor else { return };
        editor.set_dark(self.dark_ui());
        // A bookmark without a real name shows an empty field, as on the bookmarks page.
        editor.set_name_text(if title == url { SharedString::new() } else { title.into() });
        editor.set_url_text(url.clone().into());
        editor.set_folder_text(folder.into());

        // Hang it below the pointer, where the menu was, kept inside the browser window.
        let scale = self.ui.window().scale_factor();
        let ((px, py), frame) = win::cursor_and_window_rect(hwnd);
        let (w, h) = ((440.0 * scale) as i32, (250.0 * scale) as i32);
        let x = (px - (24.0 * scale) as i32).min(frame.right - w - 8).max(frame.left + 8);
        let y = (py + (12.0 * scale) as i32).min(frame.bottom - h - 8).max(frame.top + 8);
        editor.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Err(e) = editor.show() {
            log!("cannot show the bookmark editor: {e}");
            return;
        }
        win::set_enabled(hwnd, false);
        editor.invoke_begin();
        self.editing_bookmark = Some((idx, url));
    }

    pub(super) fn on_bookmark_editor(&mut self, action: EditorAction) {
        let (Some(editor), Some((idx, url))) = (&self.bookmark_editor, self.editing_bookmark.take()) else { return };
        // The list may have changed under the editor (an MCP call, a sync): find the bookmark again.
        let idx = if self.bookmarks.items().get(idx).is_some_and(|b| b.url == url) {
            Some(idx)
        } else {
            self.bookmarks.items().iter().position(|b| b.url == url)
        };
        match (action, idx) {
            (EditorAction::Save, Some(idx)) => {
                let (title, url, folder) = (editor.get_name_text(), editor.get_url_text(), editor.get_folder_text());
                self.bookmarks.update(idx, &title, &url, &folder);
            }
            (EditorAction::Remove, Some(idx)) => self.bookmarks.remove(idx),
            _ => {}
        }
        if let Some(hwnd) = self.hwnd {
            win::set_enabled(hwnd, true);
        }
        let _ = editor.hide();
        self.bookmarks.save_if_dirty();
        self.refresh_bookmarks();
        self.refresh_toolbar();
    }

    /// A bookmarks-bar folder drops down as a native menu (a Slint one would sink under the
    /// WebView), its subfolders as submenus.
    pub(super) fn bookmark_folder_menu(&mut self, path: &str, x: f32, y: f32) {
        let entries = self.bookmarks.folder_entries(path);
        self.open_bookmark_menu(entries, x, y, false);
    }

    /// The » button lists the bar's chips from the first one that did not fit.
    pub(super) fn bookmark_overflow_menu(&mut self, first: usize, x: f32, y: f32) {
        let entries = self.bar_entries().into_iter().skip(first).collect();
        self.open_bookmark_menu(entries, x, y, true);
    }

    /// Shows a menu of bookmark entries hanging from (x, y), logical pixels, and opens the pick.
    pub(super) fn open_bookmark_menu(&mut self, entries: Vec<FolderEntry>, x: f32, y: f32, right_aligned: bool) {
        let scale = self.ui.window().scale_factor();
        // Menu icons are small icons: 16 px at 100 %.
        let px = (16.0 * scale).round() as u32;
        let mut icons = MenuIcons {
            favicons: &mut self.favicons,
            px,
            folder: favicon::menu_glyph(FOLDER_GLYPH, px),
            globe: favicon::menu_glyph(GLOBE_GLYPH, px),
        };
        let menu = bookmark_menu_items(&self.bookmarks, &mut icons, entries);
        let chosen = platform::popup_menu_below(&menu, (x * scale).round() as i32, (y * scale).round() as i32, right_aligned);
        if let Some(b) = (chosen as usize).checked_sub(1).and_then(|i| self.bookmarks.items().get(i)) {
            let url = b.url.clone();
            if platform::ctrl_down() {
                self.handle_ui(UiEvent::OpenUrlNewTab(url));
            } else {
                self.open_url(url);
            }
        }
    }
}
