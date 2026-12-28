"""Interface graphique ControllVibes (Tkinter) — fenêtre personnalisée, onglets en bas, réglages."""

from __future__ import annotations

import ctypes
import sys
import time
import tkinter as tk
import webbrowser
from collections import deque
from tkinter import filedialog, font as tkfont, messagebox

import pygame
from PIL import Image, ImageDraw, ImageFont, ImageTk

import controllvibes as core
import micmix

APP_VERSION = "3.0"
SITE_URL = "https://controllvibes.vercel.app"
GITHUB_URL = "https://github.com/rotubo/ControllVibes"

BG = "#f2ecdf"
CARD = "#fbf7ef"
INK = "#2b2622"
SOFT = "#6f655a"
RULE = "#d7ccb8"
ACCENT = "#b0532c"
ACCENT_DARK = "#8e3f1e"
MOSS = "#5c6b3a"
GOLD = "#b98a3e"
CREAM = "#fff7ec"
HOVER = "#f4ecdc"
SELECTED = "#eadcc4"
DANGER = "#b23a2a"


def _family(root: tk.Misc, *names: str) -> str:
    available = set(tkfont.families(root))
    for name in names:
        if name in available:
            return name
    return names[-1]


class VolumeSlider(tk.Canvas):
    def __init__(self, master, value: float = 1.0, on_change=None, width: int = 240, height: int = 28):
        super().__init__(master, width=width, height=height, bg=BG, highlightthickness=0, bd=0, cursor="hand2")
        self.w = width
        self.h = height
        self.pad = 10
        self.value = max(0.0, min(1.0, float(value)))
        self.on_change = on_change
        self.bind("<Button-1>", self._drag)
        self.bind("<B1-Motion>", self._drag)
        self._draw()

    def set_value(self, value: float) -> None:
        self.value = max(0.0, min(1.0, float(value)))
        self._draw()

    def _drag(self, event) -> None:
        value = (event.x - self.pad) / max(1, self.w - 2 * self.pad)
        value = max(0.0, min(1.0, value))
        if abs(value - self.value) < 0.0005:
            return
        self.value = value
        self._draw()
        if self.on_change:
            self.on_change(value)

    def _draw(self) -> None:
        self.delete("all")
        y = self.h // 2
        x0, x1 = self.pad, self.w - self.pad
        self.create_line(x0, y, x1, y, fill=RULE, width=4, capstyle="round")
        xt = x0 + (x1 - x0) * self.value
        if xt > x0 + 2:
            self.create_line(x0, y, xt, y, fill=ACCENT, width=4, capstyle="round")
        self.create_oval(xt - 7, y - 7, xt + 7, y + 7, fill=ACCENT, outline=BG, width=2)


class App:
    def __init__(self, root: tk.Tk, cfg: dict, pack_override: str | None = None):
        self.root = root
        self.cfg = cfg
        self.packs = core.discover_packs()
        self.by_id = {info.id: info for info in self.packs}
        self.bank: core.PackBank | None = None
        self.listener: core.PadListener | None = None
        self.selected_id: str | None = None
        self.hover_id: str | None = None
        self.row_widgets: dict[str, tuple[tk.Widget, ...]] = {}
        self.feed_items: deque = deque(maxlen=6)
        self.feed_rows: list[tk.Widget] = []
        self._icon_cache: dict[tuple[str, int], ImageTk.PhotoImage] = {}
        self._save_job = None
        self._poll_job = None
        self._drag_offset = None
        self._hwnd = None
        self.pages: dict[str, tk.Frame] = {}
        self._tabs: dict[str, dict] = {}
        self.current_tab: str | None = None
        self._hover_tab: str | None = None

        root.title("ControllVibes")
        root.configure(bg=RULE)
        sw, sh = root.winfo_screenwidth(), root.winfo_screenheight()
        w, h = 980, 800
        x = max(0, (sw - w) // 2)
        y = max(0, (sh - h) // 2 - 10)
        root.geometry(f"{w}x{h}+{x}+{y}")
        root.overrideredirect(True)
        self._device_labels: dict[str, str] = {"Par défaut": ""}
        self.output_devices: list[str] = []
        self.virtual_output: str | None = None
        self._input_labels: dict[str, int | None] = {"Désactivée": None}
        self.mic_mixer = None
        try:
            icon_path = core.BASE_DIR / "assets" / "icon.ico"
            if icon_path.is_file():
                root.iconbitmap(default=str(icon_path))
        except Exception:
            pass
        self.topmost_var = tk.BooleanVar(value=bool(cfg.get("always_on_top", False)))
        try:
            root.attributes("-topmost", bool(cfg.get("always_on_top", False)))
        except Exception:
            pass

        ui = _family(root, "Segoe UI", "Helvetica")
        mono = _family(root, "Cascadia Mono", "Consolas", "Courier New")
        display = _family(root, "Georgia", "Times New Roman")
        symbols = _family(root, "Segoe UI Symbol", ui)
        self.f_title = tkfont.Font(family=display, size=20, weight="bold")
        self.f_big = tkfont.Font(family=display, size=26, weight="bold")
        self.f_pack = tkfont.Font(family=display, size=18, weight="bold")
        self.f_row = tkfont.Font(family="Segoe UI Semibold", size=10)
        self.f_btn = tkfont.Font(family="Segoe UI Semibold", size=10)
        self.f_body = tkfont.Font(family=ui, size=10)
        self.f_small = tkfont.Font(family=ui, size=9)
        self.f_tiny = tkfont.Font(family=ui, size=8)
        self.f_section = tkfont.Font(family=ui, size=9, weight="bold")
        self.f_sym = tkfont.Font(family=symbols, size=10)
        self.f_sym_bold = tkfont.Font(family=symbols, size=10, weight="bold")
        self.f_mono = tkfont.Font(family=mono, size=9)
        self.f_tab = tkfont.Font(family="Segoe UI Semibold", size=10)
        self.f_tab_sym = tkfont.Font(family=symbols, size=11)
        self.f_win = tkfont.Font(family=symbols, size=11)
        self.f_title_small = tkfont.Font(family=display, size=14, weight="bold")

        self._build_ui()
        self._build_rows()
        self._rebuild_output_menu()
        self._rebuild_input_menu()

        wanted = pack_override or cfg.get("pack") or core.DEFAULT_PACK
        if wanted not in self.by_id and self.packs:
            wanted = self.packs[0].id
        if wanted:
            self._load_pack(wanted, save=(wanted != cfg.get("pack")))

        self.listener = core.PadListener(
            self.bank,
            cfg.get("bindings", {}),
            float(cfg.get("trigger_press_threshold", 0.6)),
            float(cfg.get("trigger_release_threshold", 0.35)),
            on_press=self._on_press,
            on_status=self._on_status,
        )
        self._update_status(False, None)
        saved_input = self.cfg.get("input_device") or ""
        if saved_input and saved_input in self._input_labels and self._input_labels.get(saved_input) is not None:
            self.input_var.set(saved_input)
            self._apply_input(self._input_labels[saved_input], save=False)
        root.protocol("WM_DELETE_WINDOW", self._close)
        root.bind("<Up>", lambda _e: self._cycle(-1))
        root.bind("<Down>", lambda _e: self._cycle(1))
        root.update_idletasks()
        self._enable_taskbar()
        self._poll()

    # ------------------------------------------------------------------ fenêtre

    def _enable_taskbar(self) -> None:
        """Fenêtre sans bordure mais visible dans la barre des tâches (WS_EX_APPWINDOW)."""
        if sys.platform != "win32":
            return
        try:
            user32 = ctypes.windll.user32
            user32.GetWindowLongW.restype = ctypes.c_long
            hwnd = user32.GetParent(self.root.winfo_id()) or self.root.winfo_id()
            self._hwnd = hwnd
            style = user32.GetWindowLongW(hwnd, -20)
            style = (style | 0x00040000) & ~0x00000080
            user32.SetWindowLongW(hwnd, -20, style)
            user32.SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0004 | 0x0020)
        except Exception:
            self._hwnd = None

    def _start_drag(self, event) -> None:
        self._drag_offset = (event.x_root - self.root.winfo_x(), event.y_root - self.root.winfo_y())

    def _on_drag(self, event) -> None:
        if self._drag_offset is None:
            return
        x = event.x_root - self._drag_offset[0]
        y = event.y_root - self._drag_offset[1]
        self.root.geometry(f"+{x}+{y}")

    def _end_drag(self, _event=None) -> None:
        self._drag_offset = None

    def _minimize(self) -> None:
        if sys.platform == "win32":
            try:
                hwnd = self._hwnd or ctypes.windll.user32.GetParent(self.root.winfo_id())
                ctypes.windll.user32.ShowWindow(hwnd, 6)  # SW_MINIMIZE
                return
            except Exception:
                pass
        try:
            self.root.iconify()
        except Exception:
            pass

    # ------------------------------------------------------------------ layout

    def _build_ui(self) -> None:
        outer = tk.Frame(self.root, bg=RULE)
        outer.pack(fill="both", expand=True)
        shell = tk.Frame(outer, bg=BG)
        shell.pack(fill="both", expand=True, padx=1, pady=1)
        shell.grid_columnconfigure(0, weight=1)
        shell.grid_rowconfigure(2, weight=1)

        # ---- barre supérieure personnalisée (glisser + réduire + fermer)
        top = tk.Frame(shell, bg=BG)
        top.grid(row=0, column=0, sticky="ew")
        top.grid_columnconfigure(1, weight=1)

        brand = tk.Frame(top, bg=BG, cursor="fleur")
        brand.grid(row=0, column=0, sticky="w", padx=(18, 0), pady=(11, 9))
        icon_file = core.BASE_DIR / "assets" / "icon.png"
        drag_widgets = [top, brand]
        if icon_file.is_file():
            try:
                self._top_icon = ImageTk.PhotoImage(Image.open(icon_file).convert("RGBA").resize((28, 28), Image.LANCZOS))
                logo = tk.Label(brand, image=self._top_icon, bg=BG)
                logo.pack(side="left", padx=(0, 9))
                drag_widgets.append(logo)
            except Exception:
                pass
        lbl_a = tk.Label(brand, text="Controll", font=self.f_title, bg=BG, fg=INK, cursor="fleur")
        lbl_a.pack(side="left")
        lbl_b = tk.Label(brand, text="Vibes", font=self.f_title, bg=BG, fg=ACCENT, cursor="fleur")
        lbl_b.pack(side="left")
        drag_widgets += [lbl_a, lbl_b]

        self.status_label = tk.Label(top, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="e", cursor="fleur")
        self.status_label.grid(row=0, column=1, sticky="e", padx=(0, 12))
        drag_widgets.append(self.status_label)

        controls = tk.Frame(top, bg=BG)
        controls.grid(row=0, column=2, sticky="ne")
        self.min_btn = tk.Label(controls, text="–", font=self.f_win, bg=BG, fg=SOFT, width=4, pady=13, cursor="hand2")
        self.min_btn.pack(side="left")
        self.close_btn = tk.Label(controls, text="✕", font=self.f_win, bg=BG, fg=SOFT, width=4, pady=13, cursor="hand2")
        self.close_btn.pack(side="left")
        self.min_btn.bind("<Enter>", lambda _e: self.min_btn.config(bg=HOVER, fg=INK))
        self.min_btn.bind("<Leave>", lambda _e: self.min_btn.config(bg=BG, fg=SOFT))
        self.close_btn.bind("<Enter>", lambda _e: self.close_btn.config(bg=DANGER, fg=CREAM))
        self.close_btn.bind("<Leave>", lambda _e: self.close_btn.config(bg=BG, fg=SOFT))
        self.min_btn.bind("<Button-1>", lambda _e: self._minimize())
        self.close_btn.bind("<Button-1>", lambda _e: self._close())
        for widget in drag_widgets:
            widget.bind("<Button-1>", self._start_drag)
            widget.bind("<B1-Motion>", self._on_drag)
            widget.bind("<ButtonRelease-1>", self._end_drag)

        tk.Frame(shell, bg=RULE, height=1).grid(row=1, column=0, sticky="ew")

        # ---- pages
        self.page_container = tk.Frame(shell, bg=BG)
        self.page_container.grid(row=2, column=0, sticky="nsew")
        self.page_container.grid_rowconfigure(0, weight=1)
        self.page_container.grid_columnconfigure(0, weight=1)
        self._build_packs_page()
        self._build_settings_page()
        self._build_info_page()

        # ---- onglets en bas
        tk.Frame(shell, bg=RULE, height=1).grid(row=3, column=0, sticky="ew")
        self.tabbar = tk.Frame(shell, bg=BG)
        self.tabbar.grid(row=4, column=0, sticky="ew")
        tabs = (("packs", "▤", "Packs"), ("settings", "⚙", "Réglages"), ("info", "ⓘ", "Infos"))
        for index, (key, glyph, label) in enumerate(tabs):
            self.tabbar.grid_columnconfigure(index, weight=1)
            tab = tk.Frame(self.tabbar, bg=BG, cursor="hand2")
            tab.grid(row=0, column=index, sticky="ew")
            indicator = tk.Frame(tab, height=3, bg=BG)
            indicator.pack(fill="x")
            inner = tk.Frame(tab, bg=BG)
            inner.pack(pady=(9, 10))
            glyph_lbl = tk.Label(inner, text=glyph, font=self.f_tab_sym, bg=BG, fg=SOFT)
            glyph_lbl.pack(side="left", padx=(0, 7))
            text_lbl = tk.Label(inner, text=label, font=self.f_tab, bg=BG, fg=SOFT)
            text_lbl.pack(side="left")
            for widget in (tab, inner, glyph_lbl, text_lbl):
                widget.bind("<Button-1>", lambda _e, k=key: self._show_tab(k))
                widget.bind("<Enter>", lambda _e, k=key: self._tab_hover(k, True))
                widget.bind("<Leave>", lambda _e, k=key: self._tab_hover(k, False))
            self._tabs[key] = {"tab": tab, "indicator": indicator, "glyph": glyph_lbl, "text": text_lbl}
        self._show_tab("packs")

    # ------------------------------------------------------------------ pages

    def _build_packs_page(self) -> None:
        page = tk.Frame(self.page_container, bg=BG)
        page.grid(row=0, column=0, sticky="nsew")
        self.pages["packs"] = page
        page.grid_columnconfigure(0, weight=1)
        page.grid_rowconfigure(0, weight=1)

        content = tk.Frame(page, bg=BG)
        content.grid(row=0, column=0, sticky="nsew", padx=26, pady=(18, 10))
        content.grid_columnconfigure(0, weight=0, minsize=318)
        content.grid_columnconfigure(1, weight=1)
        content.grid_rowconfigure(0, weight=1)

        # --- colonne gauche : liste des packs
        left = tk.Frame(content, bg=BG)
        left.grid(row=0, column=0, sticky="nsew")
        left.grid_columnconfigure(0, weight=1)
        left.grid_rowconfigure(1, weight=1)

        left_head = tk.Frame(left, bg=BG)
        left_head.grid(row=0, column=0, sticky="ew", pady=(0, 8))
        tk.Label(left_head, text="PACKS", font=self.f_section, bg=BG, fg=ACCENT).pack(side="left")
        self.pack_count_label = tk.Label(left_head, text=str(len(self.packs)), font=self.f_small, bg=BG, fg=SOFT)
        self.pack_count_label.pack(side="right")

        list_wrap = tk.Frame(left, bg=CARD)
        list_wrap.grid(row=1, column=0, sticky="nsew")
        list_wrap.grid_columnconfigure(0, weight=1)
        list_wrap.grid_rowconfigure(0, weight=1)
        self.list_wrap = list_wrap
        self.list_canvas = tk.Canvas(list_wrap, bg=CARD, highlightthickness=0, bd=0, width=312)
        self.list_canvas.grid(row=0, column=0, sticky="nsew")
        self.list_scroll = tk.Scrollbar(
            list_wrap, orient="vertical", command=self.list_canvas.yview, bg=RULE, troughcolor=CARD,
            activebackground=SOFT, relief="flat", bd=0, highlightthickness=0, width=10,
        )
        self.list_canvas.configure(yscrollcommand=self.list_scroll.set)
        self.list_inner = tk.Frame(self.list_canvas, bg=CARD)
        self.list_window = self.list_canvas.create_window(0, 0, window=self.list_inner, anchor="nw")
        self.list_inner.bind("<Configure>", self._on_list_configure)
        self.list_canvas.bind("<Configure>", self._on_canvas_configure)
        self.list_canvas.bind("<MouseWheel>", self._on_wheel)

        self.import_btn = tk.Button(
            left, text="＋ Importer un .mechpack", command=self._import_pack, font=self.f_small, bg=BG, fg=ACCENT,
            activebackground=BG, activeforeground=ACCENT_DARK, relief="flat", bd=0, highlightthickness=0,
            cursor="hand2", padx=0, pady=0, anchor="w",
        )
        self.import_btn.grid(row=2, column=0, sticky="w", pady=(8, 0))
        self.import_btn.bind("<Enter>", lambda _e: self.import_btn.config(fg=ACCENT_DARK))
        self.import_btn.bind("<Leave>", lambda _e: self.import_btn.config(fg=ACCENT))

        # --- colonne droite : détail du pack
        self.detail = tk.Frame(content, bg=BG)
        self.detail.grid(row=0, column=1, sticky="nsew", padx=(30, 0))
        self.detail.grid_columnconfigure(0, weight=1)

        pack_head = tk.Frame(self.detail, bg=BG)
        pack_head.grid(row=0, column=0, sticky="ew")
        self.icon_label = tk.Label(pack_head, bg=BG, bd=0)
        self.icon_label.pack(side="left")
        head_text = tk.Frame(pack_head, bg=BG)
        head_text.pack(side="left", fill="x", expand=True, padx=(15, 0))
        self.pack_name = tk.Label(head_text, text="", font=self.f_pack, bg=BG, fg=INK, anchor="w")
        self.pack_name.pack(fill="x")
        self.pack_meta = tk.Label(head_text, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="w")
        self.pack_meta.pack(fill="x", pady=(3, 0))

        actions = tk.Frame(self.detail, bg=BG)
        actions.grid(row=1, column=0, sticky="w", pady=(14, 0))
        self.test_btn = tk.Button(
            actions, text="Tester le pack", command=self._test_pack, font=self.f_btn, bg=ACCENT, fg=CREAM,
            activebackground=ACCENT_DARK, activeforeground=CREAM, relief="flat", bd=0, padx=18, pady=8,
            cursor="hand2", highlightthickness=0,
        )
        self.test_btn.pack(side="left")
        self.test_btn.bind("<Enter>", lambda _e: self.test_btn.config(bg=ACCENT_DARK))
        self.test_btn.bind("<Leave>", lambda _e: self.test_btn.config(bg=ACCENT))
        self.test_hint = tk.Label(actions, text="joue un exemple de chaque son", font=self.f_small, bg=BG, fg=SOFT)
        self.test_hint.pack(side="left", padx=(12, 0))

        tk.Frame(self.detail, bg=RULE, height=1).grid(row=2, column=0, sticky="ew", pady=(18, 14))

        tk.Label(self.detail, text="RACCORDEMENTS", font=self.f_section, bg=BG, fg=ACCENT, anchor="w").grid(row=3, column=0, sticky="w")
        self.legend_frame = tk.Frame(self.detail, bg=BG)
        self.legend_frame.grid(row=4, column=0, sticky="ew", pady=(8, 0))

        tk.Frame(self.detail, bg=RULE, height=1).grid(row=5, column=0, sticky="ew", pady=(16, 14))

        tk.Label(self.detail, text="DERNIERS APPUIS", font=self.f_section, bg=BG, fg=ACCENT, anchor="w").grid(row=6, column=0, sticky="w")
        self.feed_frame = tk.Frame(self.detail, bg=BG)
        self.feed_frame.grid(row=7, column=0, sticky="nsew", pady=(8, 0))
        self.detail.grid_rowconfigure(7, weight=1)
        self._render_feed()

        tk.Label(page, text="↑ ↓  changer de pack", font=self.f_small, bg=BG, fg=SOFT).grid(row=1, column=0, sticky="e", padx=26)

    def _build_settings_page(self) -> None:
        page = tk.Frame(self.page_container, bg=BG)
        page.grid(row=0, column=0, sticky="nsew")
        self.pages["settings"] = page
        wrap = tk.Frame(page, bg=BG)
        wrap.pack(fill="both", expand=True, padx=30, pady=(20, 12))
        wrap.grid_columnconfigure(0, weight=1)

        def section(row: int, title: str) -> None:
            tk.Label(wrap, text=title, font=self.f_section, bg=BG, fg=ACCENT, anchor="w").grid(
                row=row, column=0, sticky="w", pady=(24, 0)
            )
            tk.Frame(wrap, bg=RULE, height=1).grid(row=row + 1, column=0, sticky="ew", pady=(6, 12))

        # ---- SON
        section(0, "SON")
        vol_row = tk.Frame(wrap, bg=BG)
        vol_row.grid(row=2, column=0, sticky="ew")
        tk.Label(vol_row, text="Volume", font=self.f_row, bg=BG, fg=INK, width=14, anchor="w").pack(side="left")
        self.volume_slider = VolumeSlider(vol_row, value=self.cfg.get("volume", 1.0), on_change=self._on_volume)
        self.volume_slider.pack(side="left", padx=(0, 10))
        self.volume_label = tk.Label(
            vol_row, text=f"{int(round(float(self.cfg.get('volume', 1.0)) * 100))}%", font=self.f_row, bg=BG, fg=INK,
            width=5, anchor="w",
        )
        self.volume_label.pack(side="left")
        self.boost_label = tk.Label(vol_row, text=self._boost_text(), font=self.f_small, bg=BG, fg=GOLD)
        self.boost_label.pack(side="left", padx=(6, 0))

        out_row = tk.Frame(wrap, bg=BG)
        out_row.grid(row=3, column=0, sticky="ew", pady=(16, 0))
        tk.Label(out_row, text="Sortie audio", font=self.f_row, bg=BG, fg=INK, width=14, anchor="w").pack(side="left")
        self.output_var = tk.StringVar(value="Par défaut")
        self.output_menu = tk.OptionMenu(out_row, self.output_var, "Par défaut", command=self._choose_output)
        self.output_menu.config(
            font=self.f_small, bg=CARD, fg=INK, activebackground=BG, activeforeground=INK, relief="flat", bd=0,
            highlightthickness=1, highlightbackground=RULE, highlightcolor=ACCENT, padx=8, pady=4, anchor="w",
            width=36, cursor="hand2",
        )
        self.output_menu["menu"].config(font=self.f_small, bg=CARD, fg=INK, activebackground=ACCENT, activeforeground=CREAM, bd=0, tearoff=0)
        self.output_menu.pack(side="left", padx=(0, 10))
        self.micro_btn = tk.Button(
            out_row, text="Configurer le micro virtuel", command=self._micro_action, font=self.f_small, bg=ACCENT,
            fg=CREAM, activebackground=ACCENT_DARK, activeforeground=CREAM, relief="flat", bd=0, padx=12, pady=5,
            cursor="hand2", highlightthickness=0,
        )
        self.micro_btn.pack(side="left", padx=(0, 6))
        self.refresh_btn = tk.Button(
            out_row, text="Actualiser", command=self._rebuild_output_menu, font=self.f_small, bg=BG, fg=SOFT,
            activebackground=BG, activeforeground=INK, relief="flat", bd=0, highlightthickness=0, cursor="hand2",
            padx=4, pady=4,
        )
        self.refresh_btn.pack(side="left")
        self.audio_hint = tk.Label(wrap, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="w", justify="left", wraplength=760)
        self.audio_hint.grid(row=4, column=0, sticky="w", pady=(6, 0), padx=(112, 0))

        in_row = tk.Frame(wrap, bg=BG)
        in_row.grid(row=5, column=0, sticky="ew", pady=(14, 0))
        tk.Label(in_row, text="Entrée audio", font=self.f_row, bg=BG, fg=INK, width=14, anchor="w").pack(side="left")
        self.input_var = tk.StringVar(value="Désactivée")
        self.input_menu = tk.OptionMenu(in_row, self.input_var, "Désactivée", command=self._choose_input)
        self.input_menu.config(
            font=self.f_small, bg=CARD, fg=INK, activebackground=BG, activeforeground=INK, relief="flat", bd=0,
            highlightthickness=1, highlightbackground=RULE, highlightcolor=ACCENT, padx=8, pady=4, anchor="w",
            width=36, cursor="hand2",
        )
        self.input_menu["menu"].config(font=self.f_small, bg=CARD, fg=INK, activebackground=ACCENT, activeforeground=CREAM, bd=0, tearoff=0)
        self.input_menu.pack(side="left", padx=(0, 12))
        self.mic_state_label = tk.Label(in_row, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="w")
        self.mic_state_label.pack(side="left")

        # ---- FENÊTRE
        section(6, "FENÊTRE")
        self.topmost_check = tk.Checkbutton(
            wrap, text="Rester au-dessus des autres fenêtres", variable=self.topmost_var, command=self._toggle_topmost,
            font=self.f_body, bg=BG, fg=INK, activebackground=BG, activeforeground=INK, selectcolor=CARD,
            highlightthickness=0, bd=0, cursor="hand2", padx=0, pady=0,
        )
        self.topmost_check.grid(row=8, column=0, sticky="w")

        # ---- PACKS
        section(9, "PACKS")
        self.settings_packs_label = tk.Label(wrap, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="w", justify="left")
        self.settings_packs_label.grid(row=11, column=0, sticky="w")
        packs_row = tk.Frame(wrap, bg=BG)
        packs_row.grid(row=12, column=0, sticky="w", pady=(12, 0))
        self.import_btn2 = tk.Button(
            packs_row, text="＋ Importer un .mechpack", command=self._import_pack, font=self.f_row, bg=ACCENT, fg=CREAM,
            activebackground=ACCENT_DARK, activeforeground=CREAM, relief="flat", bd=0, padx=16, pady=8,
            cursor="hand2", highlightthickness=0,
        )
        self.import_btn2.pack(side="left")
        tk.Label(packs_row, text="les packs importés sont enregistrés dans le dossier « packs » à côté de l'exe", font=self.f_small, bg=BG, fg=SOFT).pack(side="left", padx=(12, 0))

    def _build_info_page(self) -> None:
        page = tk.Frame(self.page_container, bg=BG)
        page.grid(row=0, column=0, sticky="nsew")
        self.pages["info"] = page
        wrap = tk.Frame(page, bg=BG)
        wrap.pack(fill="both", expand=True, padx=48, pady=(30, 16))
        wrap.grid_columnconfigure(0, weight=1)

        head = tk.Frame(wrap, bg=BG)
        head.grid(row=0, column=0, sticky="w")
        icon_file = core.BASE_DIR / "assets" / "icon.png"
        if icon_file.is_file():
            try:
                self._info_icon = ImageTk.PhotoImage(Image.open(icon_file).convert("RGBA").resize((76, 76), Image.LANCZOS))
                tk.Label(head, image=self._info_icon, bg=BG).pack(side="left", padx=(0, 18))
            except Exception:
                pass
        titles = tk.Frame(head, bg=BG)
        titles.pack(side="left")
        name_row = tk.Frame(titles, bg=BG)
        name_row.pack(anchor="w")
        tk.Label(name_row, text="Controll", font=self.f_big, bg=BG, fg=INK).pack(side="left")
        tk.Label(name_row, text="Vibes", font=self.f_big, bg=BG, fg=ACCENT).pack(side="left")
        tk.Label(name_row, text=f"  v{APP_VERSION}", font=self.f_mono, bg=BG, fg=SOFT).pack(side="left", anchor="s", pady=(0, 6))
        tk.Label(titles, text="Des sons de clavier mécanique sur chaque bouton de ta manette.", font=self.f_body, bg=BG, fg=SOFT).pack(anchor="w", pady=(2, 0))

        tk.Frame(wrap, bg=RULE, height=1).grid(row=1, column=0, sticky="ew", pady=(22, 16))

        tk.Label(
            wrap,
            text=(f"{len(self.packs)} packs inclus (Mechvibes, Cherry MX, Topre, EG, APEX, Rainy 75, Aula, Wooting…), studio de packs custom, "
                  "volume boosté, lecture appui + relâchement, mix micro + voix vers un micro virtuel (VB-Cable / VoiceOver) et import de packs .mechpack."),
            font=self.f_body, bg=BG, fg=INK, anchor="w", justify="left", wraplength=820,
        ).grid(row=2, column=0, sticky="w")

        links = tk.Frame(wrap, bg=BG)
        links.grid(row=3, column=0, sticky="w", pady=(20, 0))
        for label, url in (("Site web ↗", SITE_URL), ("GitHub ↗", GITHUB_URL), ("VB-Audio Virtual Cable ↗", "https://vb-audio.com/Cable/")):
            btn = tk.Button(
                links, text=label, command=lambda u=url: webbrowser.open(u), font=self.f_row, bg=BG, fg=ACCENT,
                activebackground=BG, activeforeground=ACCENT_DARK, relief="flat", bd=0, highlightthickness=0,
                cursor="hand2", padx=0, pady=4,
            )
            btn.pack(side="left", padx=(0, 22))
            btn.bind("<Enter>", lambda _e, b=btn: b.config(fg=ACCENT_DARK))
            btn.bind("<Leave>", lambda _e, b=btn: b.config(fg=ACCENT))

        tk.Frame(wrap, bg=RULE, height=1).grid(row=4, column=0, sticky="ew", pady=(20, 16))

        tk.Label(wrap, text="RACCOURCIS & ASTUCES", font=self.f_section, bg=BG, fg=ACCENT, anchor="w").grid(row=5, column=0, sticky="w")
        tips = (
            "• ↑ / ↓ dans l'onglet Packs : changer de pack\n"
            "• Glisse la barre du haut pour déplacer la fenêtre, « – » pour réduire, « ✕ » pour fermer\n"
            "• Pour envoyer les sons dans ton micro : onglet Réglages → Sortie audio = « CABLE Input », Entrée audio = ton micro, puis choisis « CABLE Output » comme micro dans Discord / ton jeu\n"
            "• Les packs custom s'importent avec « ＋ Importer un .mechpack » (bouton sous la liste ou dans Réglages)"
        )
        tk.Label(wrap, text=tips, font=self.f_small, bg=BG, fg=SOFT, anchor="w", justify="left", wraplength=820).grid(row=6, column=0, sticky="w", pady=(10, 0))

        tk.Label(
            wrap, text="Sons : Mechvibes (packs CherryMX, Topre, EG, Classic) et la bibliothèque mechvibes.com. ControllVibes est un projet indépendant.",
            font=self.f_tiny, bg=BG, fg=SOFT, anchor="w",
        ).grid(row=7, column=0, sticky="w", pady=(26, 0))

    # ------------------------------------------------------------------ onglets

    def _tab_hover(self, key: str, entering: bool) -> None:
        self._hover_tab = key if entering else (None if self._hover_tab == key else self._hover_tab)
        self._paint_tabs()

    def _show_tab(self, key: str) -> None:
        if key not in self.pages:
            return
        self.current_tab = key
        self.pages[key].tkraise()
        self._paint_tabs()

    def _paint_tabs(self) -> None:
        for key, widgets in self._tabs.items():
            active = key == self.current_tab
            color = ACCENT if active else (INK if key == self._hover_tab else SOFT)
            widgets["text"].config(fg=color)
            widgets["glyph"].config(fg=color)
            widgets["indicator"].config(bg=ACCENT if active else BG)
            widgets["tab"].config(bg=BG)

    # ------------------------------------------------------------------ liste des packs

    def _pack_icon(self, info: core.PackInfo, size: int) -> ImageTk.PhotoImage:
        key = (info.id, size)
        photo = self._icon_cache.get(key)
        if photo is not None:
            return photo
        img = None
        candidates = [core.BASE_DIR / "assets" / "pack_icons" / f"{info.id}.png"]
        if info.icon is not None:
            candidates.append(info.icon)
        for path in candidates:
            if not path.is_file():
                continue
            try:
                src = Image.open(path).convert("RGBA")
                w, h = src.size
                side = min(w, h)
                left = (w - side) // 2
                top = (h - side) // 2
                img = src.crop((left, top, left + side, top + side)).resize((size, size), Image.LANCZOS)
                break
            except Exception:
                img = None
        if img is None:
            img = self._monogram_image(info, size)
        photo = ImageTk.PhotoImage(img)
        self._icon_cache[key] = photo
        return photo

    @staticmethod
    def _monogram_image(info: core.PackInfo, size: int) -> Image.Image:
        palettes = [("#b0532c", "#fff7ec"), ("#5c6b3a", "#fff7ec"), ("#b98a3e", "#2b2622"), ("#6b5a7a", "#fff7ec"), ("#7a5140", "#fff7ec")]
        if info.kind == "classic":
            bg_c, fg_c = "#b0532c", "#fff7ec"
        else:
            bg_c, fg_c = palettes[sum(ord(c) for c in info.id) % len(palettes)]
        img = Image.new("RGBA", (size, size), bg_c)
        draw = ImageDraw.Draw(img)
        words = [w for w in info.name.replace("·", " ").replace("•", " ").split() if w]
        monogram = ("CK" if info.kind == "classic" else "".join(w[0] for w in words[:2]).upper()) or "CV"
        try:
            font = ImageFont.truetype("C:/Windows/Fonts/georgiab.ttf", max(10, int(size * 0.38)))
        except Exception:
            font = ImageFont.load_default()
        box = draw.textbbox((0, 0), monogram, font=font)
        tw, th = box[2] - box[0], box[3] - box[1]
        draw.text(((size - tw) / 2 - box[0], (size - th) / 2 - box[1]), monogram, font=font, fill=fg_c)
        return img

    def _build_rows(self) -> None:
        for widgets in self.row_widgets.values():
            widgets[0].destroy()
        self.row_widgets = {}
        self.hover_id = None
        for info in self.packs:
            row = tk.Frame(self.list_inner, bg=CARD, cursor="hand2")
            row.pack(fill="x")
            bar = tk.Frame(row, width=3, bg=CARD)
            bar.pack(side="left", fill="y")
            icon_label = tk.Label(row, image=self._pack_icon(info, 36), bg=CARD, bd=0)
            icon_label.pack(side="left", padx=(9, 8), pady=(5, 5))
            body = tk.Frame(row, bg=CARD)
            body.pack(side="left", fill="x", expand=True, padx=(0, 8), pady=(5, 5))
            name = tk.Label(body, text=info.name, font=self.f_row, bg=CARD, fg=INK, anchor="w")
            name.pack(fill="x")
            sub_text = "touches + souris" if info.kind == "classic" else f"{info.author}  ·  {info.sounds} sons"
            sub = tk.Label(body, text=sub_text, font=self.f_tiny, bg=CARD, fg=SOFT, anchor="w")
            sub.pack(fill="x")
            widgets = (row, bar, body, icon_label, name, sub)
            for widget in widgets:
                widget.bind("<Button-1>", lambda _e, pid=info.id: self._select(pid))
                widget.bind("<Enter>", lambda _e, pid=info.id: self._hover(pid, True))
                widget.bind("<Leave>", lambda _e, pid=info.id: self._hover(pid, False))
                widget.bind("<MouseWheel>", self._on_wheel)
            self.row_widgets[info.id] = widgets

    def _on_wheel(self, event) -> None:
        self.list_canvas.yview_scroll(int(-event.delta / 120), "units")

    def _on_list_configure(self, _event=None) -> None:
        self.list_canvas.configure(scrollregion=self.list_canvas.bbox("all"))
        self._sync_scrollbar()

    def _on_canvas_configure(self, event) -> None:
        self.list_canvas.itemconfigure(self.list_window, width=event.width)
        self._sync_scrollbar()

    def _sync_scrollbar(self) -> None:
        try:
            overflow = self.list_inner.winfo_reqheight() > self.list_canvas.winfo_height() + 1
        except Exception:
            overflow = False
        if overflow:
            self.list_scroll.grid(row=0, column=1, sticky="ns")
        else:
            self.list_scroll.grid_remove()
            self.list_canvas.yview_moveto(0)

    def _paint_rows(self) -> None:
        for pid, widgets in self.row_widgets.items():
            row, bar, body, icon_label, name, sub = widgets
            if pid == self.selected_id:
                fill, bar_color = SELECTED, ACCENT
            elif pid == self.hover_id:
                fill, bar_color = HOVER, HOVER
            else:
                fill, bar_color = CARD, CARD
            for widget in (row, body, icon_label, name, sub):
                widget.config(bg=fill)
            bar.config(bg=bar_color)

    def _hover(self, pid: str, entering: bool) -> None:
        if entering:
            self.hover_id = pid
        elif self.hover_id == pid:
            self.hover_id = None
        self._paint_rows()

    # ------------------------------------------------------------------ packs

    def _load_pack(self, pack_id: str, save: bool = False) -> None:
        info = self.by_id.get(pack_id)
        if info is None:
            return
        if self.bank is not None and self.bank.info.id == pack_id:
            self.selected_id = pack_id
            self._paint_rows()
            return
        self.pack_name.config(text="Chargement…")
        self.pack_meta.config(text=info.name, fg=SOFT)
        self.root.update_idletasks()
        try:
            bank = core.PackBank(info, self.cfg)
        except Exception as exc:
            if self.bank is not None:
                self._render_detail()
            else:
                self.pack_name.config(text=info.name)
                self.pack_meta.config(text=f"Erreur : {exc}", fg=ACCENT)
            return
        self.bank = bank
        self.selected_id = pack_id
        if self.listener is not None:
            self.listener.set_bank(bank)
        self.cfg["pack"] = pack_id
        self.volume_slider.set_value(bank.volume)
        self.volume_label.config(text=f"{int(round(bank.volume * 100))}%")
        if save:
            self._schedule_save(0)
        self._paint_rows()
        self._render_detail()
        self.feed_items.clear()
        self._render_feed()

    def _select(self, pack_id: str) -> None:
        if pack_id != self.selected_id:
            self._load_pack(pack_id, save=True)

    def _refresh_packs(self) -> None:
        self.packs = core.discover_packs()
        self.by_id = {info.id: info for info in self.packs}
        self._build_rows()
        self.pack_count_label.config(text=str(len(self.packs)))
        self._paint_rows()
        self.list_canvas.update_idletasks()
        self._on_list_configure()
        self._update_settings_packs_label()

    def _update_settings_packs_label(self) -> None:
        if not hasattr(self, "settings_packs_label"):
            return
        try:
            folder = core.user_packs_dir(create=False)
        except Exception:
            folder = core.APP_DIR / "packs"
        self.settings_packs_label.config(
            text=f"{len(self.packs)} packs installés  ·  packs custom enregistrés dans : {folder}"
        )

    def _import_pack(self) -> None:
        path = filedialog.askopenfilename(
            parent=self.root, title="Importer un pack (.mechpack)",
            filetypes=[("Pack ControllVibes", "*.mechpack"), ("Archive ZIP", "*.zip"), ("Tous les fichiers", "*.*")],
        )
        if not path:
            return
        try:
            info = core.import_mechpack(path)
        except Exception as exc:
            messagebox.showerror("Import impossible", str(exc), parent=self.root)
            return
        self._refresh_packs()
        self._load_pack(info.id, save=True)

    def _cycle(self, delta: int) -> None:
        if not self.packs:
            return
        ids = [info.id for info in self.packs]
        try:
            index = ids.index(self.selected_id) if self.selected_id in ids else 0
        except ValueError:
            index = 0
        self._load_pack(ids[(index + delta) % len(ids)], save=True)

    def _render_detail(self) -> None:
        if self.bank is None:
            return
        info = self.bank.info
        self._icon_photo = self._pack_icon(info, 78)
        self.icon_label.config(image=self._icon_photo)
        self.pack_name.config(text=info.name)
        parts = [info.author]
        if info.kind == "custom":
            parts.append("pack custom")
        parts.append("touches + souris" if info.kind == "classic" else f"{info.keys} touches")
        parts.append(f"{info.sounds} sons")
        if info.kind in ("v2", "custom") and not info.has_release:
            parts.append("appui seul, pas de relâchement")
        self.pack_meta.config(text="  ·  ".join(parts), fg=SOFT)
        self.test_hint.config(
            text="joue un exemple de chaque son" if info.has_release else "joue un exemple de chaque son (appui seul)"
        )
        for child in self.legend_frame.winfo_children():
            child.destroy()
        legend_bindings = getattr(self.bank, "bindings", None) or self.cfg.get("bindings", {})
        legend = core.build_legend(legend_bindings, info.kind)
        for row, (left, right) in enumerate(legend):
            tk.Label(self.legend_frame, text=left, font=self.f_sym, bg=BG, fg=INK, anchor="w").grid(row=row, column=0, sticky="w", pady=2)
            tk.Label(self.legend_frame, text="→", font=self.f_body, bg=BG, fg=SOFT).grid(row=row, column=1, padx=(14, 10), sticky="w")
            tk.Label(self.legend_frame, text=right, font=self.f_body, bg=BG, fg=MOSS, anchor="w").grid(row=row, column=2, sticky="w")

    # ------------------------------------------------------------------ sons / volume

    def _boost_text(self) -> str:
        boost = float(self.cfg.get("boost", 2.0))
        norm = bool(self.cfg.get("normalize", True))
        parts = []
        if norm:
            parts.append("normalisé")
        if boost > 1.001:
            parts.append(f"boost ×{boost:g}")
        return "  ·  ".join(parts)

    def _on_volume(self, value: float) -> None:
        self.cfg["volume"] = round(float(value), 3)
        self.volume_label.config(text=f"{int(round(value * 100))}%")
        if self.bank is not None:
            self.bank.set_volume(value)
        if self.mic_mixer is not None:
            self.mic_mixer.set_click_volume(value)
        self._schedule_save(350)

    def _schedule_save(self, delay: int) -> None:
        if self._save_job is not None:
            try:
                self.root.after_cancel(self._save_job)
            except Exception:
                pass
        self._save_job = self.root.after(delay, self._save_now)

    def _save_now(self) -> None:
        self._save_job = None
        try:
            core.save_config(self.cfg)
        except Exception:
            pass

    def _test_pack(self) -> None:
        bank = self.bank
        if bank is None:
            return
        delay = 0
        for group in bank.test_order():
            if not bank.press.get(group):
                continue
            self.root.after(delay, lambda g=group: self._play_sample(g, False))
            delay += 300
            if bank.release.get(group):
                self.root.after(delay, lambda g=group: self._play_sample(g, True))
                delay += 220

    def _play_sample(self, group: str, release: bool) -> None:
        bank = self.bank
        if bank is None:
            return
        label = bank.play(group, release=release)
        if not label:
            return
        self._on_press("test", "Test", "♪", f"{label} (relâchement)" if release else label)

    # ------------------------------------------------------------------ sortie audio / micro

    def _rebuild_output_menu(self) -> None:
        self.output_devices = core.list_output_devices()
        self.virtual_output = core.find_virtual_output(self.output_devices)
        self._device_labels = {"Par défaut": ""}
        labels = ["Par défaut"]
        for name in self.output_devices:
            label = name
            counter = 2
            while label in self._device_labels:
                label = f"{name} ({counter})"
                counter += 1
            self._device_labels[label] = name
            labels.append(label)
        menu = self.output_menu["menu"]
        menu.delete(0, "end")
        for label in labels:
            menu.add_command(label=label, command=lambda value=label: self._choose_output(value))
        current = self.cfg.get("audio_device") or ""
        current_label = next((lab for lab, dev in self._device_labels.items() if dev == current), "Par défaut")
        self.output_var.set(current_label)
        self._update_audio_hint()

    def _choose_output(self, label: str) -> None:
        self.output_var.set(label)
        device = self._device_labels.get(label, "")
        self._apply_output(device)

    def _apply_output(self, device: str) -> None:
        info = self.bank.info if getattr(self, "bank", None) is not None else None
        try:
            core.set_audio_device(device or None)
        except Exception as exc:
            messagebox.showerror("Sortie audio", f"Impossible d'ouvrir cette sortie :\n{exc}", parent=self.root)
            current = self.cfg.get("audio_device") or ""
            self.output_var.set(next((lab for lab, dev in self._device_labels.items() if dev == current), "Par défaut"))
            try:
                core.set_audio_device(current or None)
            except Exception:
                pass
            return
        self.cfg["audio_device"] = device or ""
        if info is not None and self.listener is not None:
            try:
                bank = core.PackBank(info, self.cfg)
                self.bank = bank
                self.listener.set_bank(bank)
                self.volume_slider.set_value(bank.volume)
            except Exception as exc:
                messagebox.showerror("Sortie audio", f"Sortie changée, mais sons non rechargés :\n{exc}", parent=self.root)
        if self.mic_mixer is not None:
            input_index = self._input_labels.get(self.input_var.get())
            try:
                mixer = self._new_mic_mixer(input_index)
                mixer.start()
                self._stop_mic_mixer()
                self.mic_mixer = mixer
                if self.bank is not None:
                    self.bank.player = mixer.play
            except Exception as exc:
                self._stop_mic_mixer()
                self.cfg["input_device"] = ""
                self.input_var.set("Désactivée")
                messagebox.showerror("Entrée audio", f"Sortie changée, mais le micro n'a pas pu être rouvert :\n{exc}", parent=self.root)
        self._update_audio_hint()
        self._schedule_save(0)

    def _rebuild_input_menu(self) -> None:
        self._input_labels = {"Désactivée": None}
        labels = ["Désactivée"]
        choices = micmix.list_input_choices() if micmix.available() else []
        for name, index in choices:
            label = name
            counter = 2
            while label in self._input_labels:
                label = f"{name} ({counter})"
                counter += 1
            self._input_labels[label] = index
            labels.append(label)
        menu = self.input_menu["menu"]
        menu.delete(0, "end")
        for label in labels:
            menu.add_command(label=label, command=lambda value=label: self._choose_input(value))
        current = self.cfg.get("input_device") or ""
        if current not in self._input_labels or self._input_labels.get(current) is None:
            current = "Désactivée"
            self.cfg["input_device"] = ""
        self.input_var.set(current)
        self._update_audio_hint()

    def _choose_input(self, label: str) -> None:
        self.input_var.set(label)
        self._apply_input(self._input_labels.get(label))

    def _stop_mic_mixer(self) -> None:
        if self.mic_mixer is not None:
            try:
                self.mic_mixer.stop()
            except Exception:
                pass
            self.mic_mixer = None
        if getattr(self, "bank", None) is not None:
            self.bank.player = None

    def _new_mic_mixer(self, input_index: int) -> micmix.MicMixer:
        device = self.cfg.get("audio_device") or ""
        out_index = micmix.resolve_output_index(device or None)
        monitor = None
        if core.is_virtual_output(device):
            try:
                default_out = micmix.resolve_output_index(None)
                if default_out != out_index:
                    monitor = default_out
            except Exception:
                monitor = None
        return micmix.MicMixer(
            input_index, out_index, click_volume=float(self.cfg.get("volume", 1.0)), monitor_index=monitor
        )

    def _apply_input(self, index: int | None, save: bool = True) -> None:
        label = next((lab for lab, idx in self._input_labels.items() if idx == index), "Désactivée")
        self._stop_mic_mixer()
        if index is None:
            self.cfg["input_device"] = ""
            self._update_audio_hint()
            if save:
                self._schedule_save(0)
            return
        try:
            mixer = self._new_mic_mixer(index)
            mixer.start()
        except Exception as exc:
            self.cfg["input_device"] = ""
            self.input_var.set("Désactivée")
            self._update_audio_hint()
            if save:
                self._schedule_save(0)
            messagebox.showerror("Entrée audio", f"Impossible d'ouvrir le micro :\n{exc}", parent=self.root)
            return
        self.mic_mixer = mixer
        if self.bank is not None:
            self.bank.player = mixer.play
        self.cfg["input_device"] = label
        self._update_audio_hint()
        if save:
            self._schedule_save(0)

    def _update_audio_hint(self) -> None:
        if not hasattr(self, "audio_hint"):
            return
        device = self.cfg.get("audio_device") or ""
        mic_on = getattr(self, "mic_mixer", None) is not None
        if mic_on and core.is_virtual_output(device):
            self.micro_btn.config(text="Micro virtuel actif", bg=MOSS, activebackground="#4a5730")
            hint, fg = (
                "Micro virtuel actif : ta voix + les sons partent dans le câble (choisis « CABLE Output » comme micro dans Discord/jeu) et tu entends les clics dans ton casque.",
                MOSS,
            )
        elif mic_on:
            if self.virtual_output:
                self.micro_btn.config(text="Envoyer dans le micro", bg=MOSS, activebackground="#4a5730")
            else:
                self.micro_btn.config(text="Configurer le micro virtuel", bg=ACCENT, activebackground=ACCENT_DARK)
            hint, fg = (
                f"Mix micro actif vers « {device or 'Par défaut'} » : ta voix et les sons sont mélangés. Pour le micro des amis : choisis « CABLE Input » en sortie.",
                MOSS,
            )
        elif core.is_virtual_output(device):
            self.micro_btn.config(text="Micro virtuel actif", bg=MOSS, activebackground="#4a5730")
            hint, fg = (
                f"Micro virtuel actif ({device}) : dans Discord/jeu, choisis « CABLE Output » (ou l'entrée VoiceMeeter) comme micro.",
                MOSS,
            )
        elif self.virtual_output:
            self.micro_btn.config(text="Envoyer dans le micro", bg=MOSS, activebackground="#4a5730")
            hint, fg = (
                f"Micro virtuel détecté ({self.virtual_output}) : clique sur « Envoyer dans le micro » pour router les sons dedans.",
                SOFT,
            )
        else:
            self.micro_btn.config(text="Configurer le micro virtuel", bg=ACCENT, activebackground=ACCENT_DARK)
            hint, fg = (
                "Micro : installe VB-Audio Virtual Cable, puis choisis « CABLE Input » ici et « CABLE Output » comme micro dans Discord/jeu.",
                SOFT,
            )
        self.audio_hint.config(text=hint, fg=fg)
        if hasattr(self, "mic_state_label"):
            if mic_on:
                self.mic_state_label.config(text="● Micro ouvert — voix + sons mélangés", fg=MOSS)
            else:
                self.mic_state_label.config(text="Choisis un micro pour mélanger ta voix aux clics.", fg=SOFT)

    def _micro_action(self) -> None:
        self._rebuild_output_menu()
        device = self.cfg.get("audio_device") or ""
        if core.is_virtual_output(device):
            messagebox.showinfo(
                "Micro virtuel",
                "C'est déjà actif !\n\nDans Discord, ton jeu ou OBS, choisis « CABLE Output » (ou l'entrée VoiceMeeter) comme microphone.",
                parent=self.root,
            )
            return
        if self.virtual_output:
            label = next((lab for lab, dev in self._device_labels.items() if dev == self.virtual_output), None)
            if label:
                self._choose_output(label)
            return
        open_it = messagebox.askyesno(
            "Micro virtuel",
            "Pour que tes amis entendent les sons du clavier dans ton micro, il faut un câble audio virtuel (gratuit) :\n\n"
            "1. Installe VB-Audio Virtual Cable (redémarrage conseillé)\n"
            "2. Reviens ici et clique sur « Configurer le micro virtuel » → l'app bascule sur « CABLE Input »\n"
            "3. Dans Discord / ton jeu / OBS, choisis « CABLE Output » comme micro\n\n"
            "Ouvrir vb-audio.com/cable dans le navigateur ?",
            parent=self.root,
        )
        if open_it:
            webbrowser.open("https://vb-audio.com/Cable/")

    def _toggle_topmost(self) -> None:
        value = bool(self.topmost_var.get())
        self.cfg["always_on_top"] = value
        try:
            self.root.attributes("-topmost", value)
        except Exception:
            pass
        self._schedule_save(0)

    # ------------------------------------------------------------------ manette / feed

    def _on_press(self, key: str, human: str, sym: str, label: str) -> None:
        self.feed_items.appendleft((time.strftime("%H:%M:%S"), sym, human, label))
        self._render_feed()

    def _on_status(self, connected: bool, name: str | None) -> None:
        self._update_status(connected, name)

    def _update_status(self, connected: bool, name: str | None) -> None:
        if connected:
            self.status_label.config(text=f"●  Connectée — {name}", fg=MOSS)
        else:
            self.status_label.config(text="○  Manette en attente", fg=SOFT)

    def _render_feed(self) -> None:
        for child in self.feed_frame.winfo_children():
            child.destroy()
        for col in range(5):
            self.feed_frame.grid_columnconfigure(col, weight=0)
        self.feed_frame.grid_columnconfigure(2, minsize=110)
        if not self.feed_items:
            tk.Label(self.feed_frame, text="Appuie sur un bouton de la manette…", font=self.f_small, bg=BG, fg=SOFT, anchor="w").grid(row=0, column=0, sticky="w")
            return
        for row, (stamp, sym, human, label) in enumerate(self.feed_items):
            tk.Label(self.feed_frame, text=stamp, font=self.f_mono, bg=BG, fg=SOFT, anchor="w").grid(row=row, column=0, sticky="w", padx=(0, 14), pady=2)
            tk.Label(self.feed_frame, text=sym, font=self.f_sym_bold, bg=BG, fg=INK, anchor="w", width=3).grid(row=row, column=1, sticky="w", pady=2)
            tk.Label(self.feed_frame, text=human, font=self.f_body, bg=BG, fg=INK, anchor="w").grid(row=row, column=2, sticky="w", pady=2)
            tk.Label(self.feed_frame, text="→", font=self.f_body, bg=BG, fg=SOFT).grid(row=row, column=3, padx=(2, 10), sticky="w", pady=2)
            tk.Label(self.feed_frame, text=label, font=self.f_body, bg=BG, fg=MOSS, anchor="w").grid(row=row, column=4, sticky="w", pady=2)

    def _poll(self) -> None:
        if self.listener is not None:
            try:
                self.listener.poll()
            except Exception:
                pass
        self._poll_job = self.root.after(10, self._poll)

    def _close(self) -> None:
        self._stop_mic_mixer()
        if self._save_job is not None:
            try:
                self.root.after_cancel(self._save_job)
            except Exception:
                pass
        try:
            core.save_config(self.cfg)
        except Exception:
            pass
        try:
            self.root.destroy()
        except Exception:
            pass


def run_gui(cfg: dict, pack_override: str | None = None) -> int:
    core.init_audio(cfg.get("audio_device") or None)
    root = tk.Tk()
    try:
        App(root, cfg, pack_override)
    except Exception:
        try:
            root.destroy()
        except Exception:
            pass
        try:
            pygame.quit()
        except Exception:
            pass
        raise
    root.mainloop()
    try:
        pygame.quit()
    except Exception:
        pass
    return 0
