"""Interface graphique ControllVibes (Tkinter)."""

from __future__ import annotations

import time
import tkinter as tk
from collections import deque
from tkinter import filedialog, font as tkfont, messagebox

import pygame
from PIL import Image, ImageDraw, ImageFont, ImageTk

import controllvibes as core
import micmix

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


def _family(root: tk.Misc, *names: str) -> str:
    available = set(tkfont.families(root))
    for name in names:
        if name in available:
            return name
    return names[-1]


class VolumeSlider(tk.Canvas):
    def __init__(self, master, value: float = 0.8, on_change=None, width: int = 220, height: int = 28):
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
        self._icon_photo = None
        self._save_job = None
        self._poll_job = None
        self._scroll_px = 0.0
        self._scroll_target = 0.0
        self._scroll_anim = None
        self._applying_scroll = False

        root.title("ControllVibes")
        root.configure(bg=BG)
        root.geometry("960x850")
        root.minsize(900, 770)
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
        self.f_title = tkfont.Font(family=display, size=22, weight="bold")
        self.f_pack = tkfont.Font(family=display, size=17, weight="bold")
        self.f_row = tkfont.Font(family="Segoe UI Semibold", size=10)
        self.f_btn = tkfont.Font(family="Segoe UI Semibold", size=10)
        self.f_body = tkfont.Font(family=ui, size=10)
        self.f_small = tkfont.Font(family=ui, size=9)
        self.f_tiny = tkfont.Font(family=ui, size=8)
        self.f_section = tkfont.Font(family=ui, size=9, weight="bold")
        self.f_sym = tkfont.Font(family=symbols, size=10)
        self.f_sym_bold = tkfont.Font(family=symbols, size=10, weight="bold")
        self.f_mono = tkfont.Font(family=mono, size=9)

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
        self._poll()

    # ------------------------------------------------------------------ layout

    def _build_ui(self) -> None:
        outer = tk.Frame(self.root, bg=BG)
        outer.pack(fill="both", expand=True, padx=30, pady=(20, 16))
        outer.grid_columnconfigure(0, weight=0)
        outer.grid_columnconfigure(1, weight=1)
        outer.grid_rowconfigure(2, weight=1)

        header = tk.Frame(outer, bg=BG)
        header.grid(row=0, column=0, columnspan=2, sticky="ew")
        header.grid_columnconfigure(0, weight=1)
        title_frame = tk.Frame(header, bg=BG)
        title_frame.grid(row=0, column=0, sticky="w")
        tk.Label(title_frame, text="Controll", font=self.f_title, bg=BG, fg=INK).pack(side="left")
        tk.Label(title_frame, text="Vibes", font=self.f_title, bg=BG, fg=ACCENT).pack(side="left")
        tk.Label(
            header,
            text="Choisis ta sonorité, appuie sur les boutons de la manette.",
            font=self.f_body,
            bg=BG,
            fg=SOFT,
        ).grid(row=1, column=0, sticky="w", pady=(1, 0))
        self.status_label = tk.Label(header, text="", font=self.f_row, bg=BG, fg=SOFT)
        self.status_label.grid(row=0, column=1, rowspan=2, sticky="e")

        tk.Frame(outer, bg=RULE, height=1).grid(row=1, column=0, columnspan=2, sticky="ew", pady=(14, 16))

        content = tk.Frame(outer, bg=BG)
        content.grid(row=2, column=0, columnspan=2, sticky="nsew")
        content.grid_columnconfigure(0, weight=0, minsize=286)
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
        self.list_canvas = tk.Canvas(list_wrap, bg=CARD, highlightthickness=0, bd=0, width=282)
        self.list_canvas.grid(row=0, column=0, sticky="nsew")
        self.list_scroll = tk.Scrollbar(
            list_wrap,
            orient="vertical",
            command=self.list_canvas.yview,
            bg=RULE,
            troughcolor=CARD,
            activebackground=SOFT,
            relief="flat",
            bd=0,
            highlightthickness=0,
            width=10,
        )
        self.list_canvas.configure(yscrollcommand=self._on_yscroll)
        self.list_inner = tk.Frame(self.list_canvas, bg=CARD)
        self.list_window = self.list_canvas.create_window(0, 0, window=self.list_inner, anchor="nw")
        self.list_inner.bind("<Configure>", self._on_list_configure)
        self.list_canvas.bind("<Configure>", self._on_canvas_configure)
        self.list_canvas.bind("<MouseWheel>", self._on_wheel)
        self.list_canvas.bind("<Button-4>", lambda _e: self._on_wheel_delta(120))
        self.list_canvas.bind("<Button-5>", lambda _e: self._on_wheel_delta(-120))
        self.list_scroll.bind("<ButtonRelease-1>", self._sync_scroll_from_canvas)

        self.import_btn = tk.Button(
            left,
            text="＋ Importer un .mechpack",
            command=self._import_pack,
            font=self.f_small,
            bg=BG,
            fg=ACCENT,
            activebackground=BG,
            activeforeground=ACCENT_DARK,
            relief="flat",
            bd=0,
            highlightthickness=0,
            cursor="hand2",
            padx=0,
            pady=0,
            anchor="w",
        )
        self.import_btn.grid(row=2, column=0, sticky="w", pady=(8, 0))
        self.import_btn.bind("<Enter>", lambda _e: self.import_btn.config(fg=ACCENT_DARK))
        self.import_btn.bind("<Leave>", lambda _e: self.import_btn.config(fg=ACCENT))

        # --- colonne droite : détail du pack
        self.detail = tk.Frame(content, bg=BG)
        self.detail.grid(row=0, column=1, sticky="nsew", padx=(34, 0))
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
            actions,
            text="Tester le pack",
            command=self._test_pack,
            font=self.f_btn,
            bg=ACCENT,
            fg=CREAM,
            activebackground=ACCENT_DARK,
            activeforeground=CREAM,
            relief="flat",
            bd=0,
            padx=18,
            pady=8,
            cursor="hand2",
            highlightthickness=0,
        )
        self.test_btn.pack(side="left")
        self.test_btn.bind("<Enter>", lambda _e: self.test_btn.config(bg=ACCENT_DARK))
        self.test_btn.bind("<Leave>", lambda _e: self.test_btn.config(bg=ACCENT))
        self.test_hint = tk.Label(
            actions, text="joue un exemple de chaque son", font=self.f_small, bg=BG, fg=SOFT
        )
        self.test_hint.pack(side="left", padx=(12, 0))

        tk.Frame(self.detail, bg=RULE, height=1).grid(row=2, column=0, sticky="ew", pady=(18, 14))

        tk.Label(self.detail, text="RACCORDEMENTS", font=self.f_section, bg=BG, fg=ACCENT, anchor="w").grid(
            row=3, column=0, sticky="w"
        )
        self.legend_frame = tk.Frame(self.detail, bg=BG)
        self.legend_frame.grid(row=4, column=0, sticky="ew", pady=(8, 0))

        tk.Frame(self.detail, bg=RULE, height=1).grid(row=5, column=0, sticky="ew", pady=(16, 14))

        tk.Label(self.detail, text="DERNIERS APPUIS", font=self.f_section, bg=BG, fg=ACCENT, anchor="w").grid(
            row=6, column=0, sticky="w"
        )
        self.feed_frame = tk.Frame(self.detail, bg=BG)
        self.feed_frame.grid(row=7, column=0, sticky="nsew", pady=(8, 0))
        self.detail.grid_rowconfigure(7, weight=1)
        self._render_feed()

        # --- pied de page : volume
        tk.Frame(outer, bg=RULE, height=1).grid(row=3, column=0, columnspan=2, sticky="ew", pady=(10, 10))
        footer = tk.Frame(outer, bg=BG)
        footer.grid(row=4, column=0, columnspan=2, sticky="ew")
        footer.grid_columnconfigure(4, weight=1)
        tk.Label(footer, text="VOLUME", font=self.f_section, bg=BG, fg=ACCENT).grid(row=0, column=0, sticky="w")
        self.volume_slider = VolumeSlider(footer, value=self.cfg.get("volume", 1.0), on_change=self._on_volume)
        self.volume_slider.grid(row=0, column=1, sticky="w", padx=(14, 8))
        self.volume_label = tk.Label(
            footer,
            text=f"{int(round(float(self.cfg.get('volume', 1.0)) * 100))}%",
            font=self.f_row,
            bg=BG,
            fg=INK,
            width=5,
            anchor="w",
        )
        self.volume_label.grid(row=0, column=2, sticky="w")
        self.boost_label = tk.Label(
            footer,
            text=self._boost_text(),
            font=self.f_small,
            bg=BG,
            fg=GOLD,
        )
        self.boost_label.grid(row=0, column=3, sticky="w")
        self.topmost_check = tk.Checkbutton(
            footer,
            text="Rester au-dessus",
            variable=self.topmost_var,
            command=self._toggle_topmost,
            font=self.f_small,
            bg=BG,
            fg=INK,
            activebackground=BG,
            activeforeground=INK,
            selectcolor=CARD,
            highlightthickness=0,
            bd=0,
            cursor="hand2",
            padx=0,
            pady=0,
        )
        self.topmost_check.grid(row=0, column=5, sticky="e", padx=(0, 18))
        tk.Label(footer, text="↑ ↓  changer de pack", font=self.f_small, bg=BG, fg=SOFT).grid(
            row=0, column=6, sticky="e"
        )

        # --- sortie audio / micro virtuel
        audio_bar = tk.Frame(outer, bg=BG)
        audio_bar.grid(row=5, column=0, columnspan=2, sticky="ew", pady=(8, 0))
        audio_bar.grid_columnconfigure(5, weight=1)
        tk.Label(audio_bar, text="SORTIE AUDIO", font=self.f_section, bg=BG, fg=ACCENT).grid(
            row=0, column=0, sticky="w"
        )
        self.output_var = tk.StringVar(value="Par défaut")
        self.output_menu = tk.OptionMenu(audio_bar, self.output_var, "Par défaut", command=self._choose_output)
        self.output_menu.config(
            font=self.f_small,
            bg=CARD,
            fg=INK,
            activebackground=BG,
            activeforeground=INK,
            relief="flat",
            bd=0,
            highlightthickness=1,
            highlightbackground=RULE,
            highlightcolor=ACCENT,
            padx=8,
            pady=4,
            anchor="w",
            width=38,
            cursor="hand2",
        )
        self.output_menu["menu"].config(
            font=self.f_small, bg=CARD, fg=INK, activebackground=ACCENT, activeforeground=CREAM, bd=0, tearoff=0
        )
        self.output_menu.grid(row=0, column=1, sticky="w", padx=(12, 10))
        self.micro_btn = tk.Button(
            audio_bar,
            text="Configurer le micro virtuel",
            command=self._micro_action,
            font=self.f_small,
            bg=ACCENT,
            fg=CREAM,
            activebackground=ACCENT_DARK,
            activeforeground=CREAM,
            relief="flat",
            bd=0,
            padx=12,
            pady=5,
            cursor="hand2",
            highlightthickness=0,
        )
        self.micro_btn.grid(row=0, column=2, sticky="w", padx=(0, 6))
        self.refresh_btn = tk.Button(
            audio_bar,
            text="Actualiser",
            command=self._rebuild_output_menu,
            font=self.f_small,
            bg=BG,
            fg=SOFT,
            activebackground=BG,
            activeforeground=INK,
            relief="flat",
            bd=0,
            highlightthickness=0,
            cursor="hand2",
            padx=4,
            pady=4,
        )
        self.refresh_btn.grid(row=0, column=3, sticky="w")

        tk.Label(audio_bar, text="ENTRÉE AUDIO", font=self.f_section, bg=BG, fg=ACCENT).grid(
            row=1, column=0, sticky="w", pady=(7, 0)
        )
        self.input_var = tk.StringVar(value="Désactivée")
        self.input_menu = tk.OptionMenu(audio_bar, self.input_var, "Désactivée", command=self._choose_input)
        self.input_menu.config(
            font=self.f_small,
            bg=CARD,
            fg=INK,
            activebackground=BG,
            activeforeground=INK,
            relief="flat",
            bd=0,
            highlightthickness=1,
            highlightbackground=RULE,
            highlightcolor=ACCENT,
            padx=8,
            pady=4,
            anchor="w",
            width=38,
            cursor="hand2",
        )
        self.input_menu["menu"].config(
            font=self.f_small, bg=CARD, fg=INK, activebackground=ACCENT, activeforeground=CREAM, bd=0, tearoff=0
        )
        self.input_menu.grid(row=1, column=1, sticky="w", padx=(12, 10), pady=(7, 0))
        self.mic_state_label = tk.Label(audio_bar, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="w")
        self.mic_state_label.grid(row=1, column=2, columnspan=4, sticky="w", pady=(7, 0))

        self.audio_hint = tk.Label(audio_bar, text="", font=self.f_small, bg=BG, fg=SOFT, anchor="w")
        self.audio_hint.grid(row=2, column=0, columnspan=6, sticky="w", pady=(5, 0))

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
            body = tk.Frame(row, bg=CARD)
            body.pack(side="left", fill="x", expand=True, padx=(11, 8), pady=(3, 3))
            name = tk.Label(body, text=info.name, font=self.f_row, bg=CARD, fg=INK, anchor="w")
            name.pack(fill="x")
            sub_text = (
                "touches + souris" if info.kind == "classic" else f"{info.author}  ·  {info.sounds} sons"
            )
            sub = tk.Label(body, text=sub_text, font=self.f_tiny, bg=CARD, fg=SOFT, anchor="w")
            sub.pack(fill="x")
            widgets = (row, bar, body, name, sub)
            for widget in widgets:
                widget.bind("<Button-1>", lambda _e, pid=info.id: self._select(pid))
                widget.bind("<Enter>", lambda _e, pid=info.id: self._hover(pid, True))
                widget.bind("<Leave>", lambda _e, pid=info.id: self._hover(pid, False))
                widget.bind("<MouseWheel>", self._on_wheel)
            self.row_widgets[info.id] = widgets

    # ------------------------------------------------------------ defilement fluide

    def _max_scroll(self) -> float:
        try:
            return float(max(0, self.list_inner.winfo_reqheight() - self.list_canvas.winfo_height()))
        except Exception:
            return 0.0

    def _on_yscroll(self, first, last) -> None:
        self.list_scroll.set(first, last)
        if self._scroll_anim is None and not self._applying_scroll:
            self._sync_scroll_from_canvas()

    def _sync_scroll_from_canvas(self, _event=None) -> None:
        try:
            first = float(self.list_canvas.yview()[0])
        except Exception:
            return
        self._scroll_px = first * self._max_scroll()
        self._scroll_target = self._scroll_px

    def _on_wheel(self, event) -> None:
        self._on_wheel_delta(event.delta if abs(event.delta) < 120 else event.delta)

    def _on_wheel_delta(self, delta: float) -> None:
        if self._max_scroll() <= 0:
            return
        step = (delta / 120.0) * 118.0
        self._scroll_to(self._scroll_target - step)

    def _scroll_to(self, px: float) -> None:
        self._scroll_target = max(0.0, min(self._max_scroll(), float(px)))
        if self._scroll_anim is None:
            self._scroll_anim = self.root.after(10, self._scroll_tick)

    def _scroll_tick(self) -> None:
        self._scroll_anim = None
        diff = self._scroll_target - self._scroll_px
        if abs(diff) < 0.7:
            self._scroll_px = self._scroll_target
            self._apply_scroll()
            return
        self._scroll_px += diff * 0.24
        self._apply_scroll()
        self._scroll_anim = self.root.after(12, self._scroll_tick)

    def _apply_scroll(self) -> None:
        maximum = self._max_scroll()
        self._applying_scroll = True
        try:
            if maximum <= 0:
                self.list_canvas.yview_moveto(0.0)
            else:
                self.list_canvas.yview_moveto(max(0.0, min(1.0, self._scroll_px / maximum)))
        finally:
            self._applying_scroll = False

    def _ensure_visible(self, pid: str) -> None:
        widgets = self.row_widgets.get(pid)
        if not widgets:
            return
        row = widgets[0]
        try:
            y0 = float(row.winfo_y())
            y1 = y0 + float(row.winfo_height())
            view_h = float(self.list_canvas.winfo_height())
        except Exception:
            return
        pad = 10.0
        top = self._scroll_px
        if y0 < top + pad:
            self._scroll_to(y0 - pad)
        elif y1 > top + view_h - pad:
            self._scroll_to(y1 - view_h + pad)

    def _on_list_configure(self, _event=None) -> None:
        self.list_canvas.configure(scrollregion=self.list_canvas.bbox("all"))
        self._sync_scrollbar()

    def _on_canvas_configure(self, event) -> None:
        self.list_canvas.itemconfigure(self.list_window, width=event.width)
        self._sync_scrollbar()
        maximum = self._max_scroll()
        if self._scroll_target > maximum:
            self._scroll_target = maximum
        if self._scroll_px > maximum:
            self._scroll_px = maximum
        self._apply_scroll()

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
            row, bar, body, name, sub = widgets
            if pid == self.selected_id:
                fill, bar_color = SELECTED, ACCENT
            elif pid == self.hover_id:
                fill, bar_color = HOVER, HOVER
            else:
                fill, bar_color = CARD, CARD
            for widget in (row, body, name, sub):
                widget.config(bg=fill)
            bar.config(bg=bar_color)

    def _hover(self, pid: str, entering: bool) -> None:
        if entering:
            self.hover_id = pid
        elif self.hover_id == pid:
            self.hover_id = None
        self._paint_rows()

    # ------------------------------------------------------------------ packs

    def _make_icon(self, info: core.PackInfo) -> ImageTk.PhotoImage:
        size = 68
        img = None
        if info.icon and info.icon.is_file():
            try:
                src = Image.open(info.icon).convert("RGB")
                w, h = src.size
                side = min(w, h)
                left = (w - side) // 2
                top = (h - side) // 2
                img = src.crop((left, top, left + side, top + side)).resize((size, size), Image.LANCZOS)
            except Exception:
                img = None
        if img is None:
            palettes = [
                ("#b0532c", "#fff7ec"),
                ("#5c6b3a", "#fff7ec"),
                ("#b98a3e", "#2b2622"),
                ("#6b5a7a", "#fff7ec"),
                ("#7a5140", "#fff7ec"),
            ]
            if info.id == "classic":
                bg_c, fg_c = "#b0532c", "#fff7ec"
            else:
                bg_c, fg_c = palettes[sum(ord(c) for c in info.id) % len(palettes)]
            img = Image.new("RGB", (size, size), bg_c)
            draw = ImageDraw.Draw(img)
            if info.kind == "classic":
                monogram = "CK"
            else:
                words = [w for w in info.name.replace("·", " ").split() if w]
                monogram = "".join(w[0] for w in words[:2]).upper()
            try:
                font = ImageFont.truetype("C:/Windows/Fonts/georgiab.ttf", 26)
            except Exception:
                font = ImageFont.load_default()
            box = draw.textbbox((0, 0), monogram, font=font)
            tw, th = box[2] - box[0], box[3] - box[1]
            draw.text(((size - tw) / 2 - box[0], (size - th) / 2 - box[1]), monogram, font=font, fill=fg_c)
        photo = ImageTk.PhotoImage(img)
        return photo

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
            self._ensure_visible(pack_id)

    def _refresh_packs(self) -> None:
        self.packs = core.discover_packs()
        self.by_id = {info.id: info for info in self.packs}
        self._build_rows()
        self.pack_count_label.config(text=str(len(self.packs)))
        self._paint_rows()
        self.list_canvas.update_idletasks()
        self._on_list_configure()
        self._scroll_to(self._scroll_target)

    def _import_pack(self) -> None:
        path = filedialog.askopenfilename(
            parent=self.root,
            title="Importer un pack (.mechpack)",
            filetypes=[
                ("Pack ControllVibes", "*.mechpack"),
                ("Archive ZIP", "*.zip"),
                ("Tous les fichiers", "*.*"),
            ],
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
        self._icon_photo = self._make_icon(info)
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
            tk.Label(self.legend_frame, text=left, font=self.f_sym, bg=BG, fg=INK, anchor="w").grid(
                row=row, column=0, sticky="w", pady=2
            )
            tk.Label(self.legend_frame, text="→", font=self.f_body, bg=BG, fg=SOFT).grid(
                row=row, column=1, padx=(14, 10), sticky="w"
            )
            tk.Label(self.legend_frame, text=right, font=self.f_body, bg=BG, fg=MOSS, anchor="w").grid(
                row=row, column=2, sticky="w"
            )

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
                messagebox.showerror(
                    "Entrée audio", f"Sortie changée, mais le micro n'a pas pu être rouvert :\n{exc}", parent=self.root
                )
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
            input_index,
            out_index,
            click_volume=float(self.cfg.get("volume", 1.0)),
            monitor_index=monitor,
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
                self.mic_state_label.config(
                    text="● Micro ouvert — voix + sons mélangés", fg=MOSS
                )
            else:
                self.mic_state_label.config(
                    text="Choisis un micro pour mélanger ta voix aux clics.", fg=SOFT
                )

    def _micro_action(self) -> None:
        import webbrowser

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
            tk.Label(
                self.feed_frame,
                text="Appuie sur un bouton de la manette…",
                font=self.f_small,
                bg=BG,
                fg=SOFT,
                anchor="w",
            ).grid(row=0, column=0, sticky="w")
            return
        for row, (stamp, sym, human, label) in enumerate(self.feed_items):
            tk.Label(self.feed_frame, text=stamp, font=self.f_mono, bg=BG, fg=SOFT, anchor="w").grid(
                row=row, column=0, sticky="w", padx=(0, 14), pady=2
            )
            tk.Label(self.feed_frame, text=sym, font=self.f_sym_bold, bg=BG, fg=INK, anchor="w", width=3).grid(
                row=row, column=1, sticky="w", pady=2
            )
            tk.Label(self.feed_frame, text=human, font=self.f_body, bg=BG, fg=INK, anchor="w").grid(
                row=row, column=2, sticky="w", pady=2
            )
            tk.Label(self.feed_frame, text="→", font=self.f_body, bg=BG, fg=SOFT).grid(
                row=row, column=3, padx=(2, 10), sticky="w", pady=2
            )
            tk.Label(self.feed_frame, text=label, font=self.f_body, bg=BG, fg=MOSS, anchor="w").grid(
                row=row, column=4, sticky="w", pady=2
            )

    def _poll(self) -> None:
        if self.listener is not None:
            try:
                self.listener.poll()
            except Exception:
                pass
        self._poll_job = self.root.after(10, self._poll)

    def _close(self) -> None:
        self._stop_mic_mixer()
        if self._scroll_anim is not None:
            try:
                self.root.after_cancel(self._scroll_anim)
            except Exception:
                pass
            self._scroll_anim = None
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
