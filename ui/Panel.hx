import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextFormatAlign;
import Art;
import Flow;
import Grid;
import Pad;
import Rows;
import Title;
import Txt;

/** The tabs: a bar of glass at the lower end, like that of an app. */
class Tabs extends Sprite {
	static var NAMES = ["Wardrobe", "Brands", "Characters", "Skin & Body", "Settings"];
	static var ICONS = ["hanger", "label", "person", "biceps", "gear"];
	static var DIM = [0xB9BBC8, 0xAEB0BE, 0x9C9CAA, 0x666674, 0x3C3C48, -1];
	static var LIT = [0xFFFFFF, 0xF2ECFF, 0xE0E0EC, 0xB0B0C0, 0x50505C, 0x1A0F33];
	static var GREY = [0xECEDF1, 0xDDDEE4, 0xC2C3CB, 0x7D7E87, 0x3A3B42, -1];
	static inline var H = 68.0;

	/** How far apart they are. */
	var apart = Fit.row / 5;
	var names:Array<Word> = [];
	var dim:Array<Shape> = [];
	var bright:Array<Shape> = [];
	var bar:Shape;
	var goal = 0.0;
	var now = -1;

	public function new() {
		super();
		var tray = new Shape();
		addChild(tray);
		Paint.tray(tray.graphics, 0, 0, Fit.row, H, H / 2);
		bar = new Shape();
		addChild(bar);
		Paint.lens(bar.graphics, 4, 4, apart - 8, H - 8, H / 2 - 4);
		for (i in 0...NAMES.length) tab(i);
	}

	function tab(i:Int) {
		dim.push(picture(i, Paint.clear ? GREY : DIM));
		bright.push(picture(i, Paint.clear ? Paint.tones(0) : LIT));
		bright[i].visible = false;
		var t = Txt.strong(this, 13, TextFormatAlign.CENTER);
		Txt.put(t, i * apart - 6, 41, apart + 12, NAMES[i], Paint.MUTED);
		names.push(t);
	}

	function picture(i:Int, colors:Array<Int>):Shape {
		var s = new Shape();
		s.x = i * apart + apart / 2 - 17;
		s.y = 7;
		addChild(s);
		Art.draw(s.graphics, ICONS[i], 0, 0, 34, colors);
		return s;
	}

	public function show(tab:Int, jump:Bool) {
		goal = tab * apart;
		if (jump) bar.x = goal;
		if (tab == now) return;
		now = tab;
		for (i in 0...names.length) {
			names[i].textColor = i == tab ? Paint.TEXT : Paint.MUTED;
			bright[i].visible = i == tab;
			dim[i].visible = i != tab;
		}
	}

	public function step() {
		var d = goal - bar.x;
		bar.x = Math.abs(d) < 0.5 ? goal : bar.x + d * 0.35;
	}
}

/** The keys and what they do, each key on a cap. */
class Hints extends Sprite {
	static inline var MOST = 8;
	/** One that is two buttons of a controller needs two. */
	static inline var KEYS = 13;

	var caps:Shape;
	var keys:Array<Word> = [];
	var words:Array<Word> = [];
	var used = 0;
	var last = "";
	/** The key that opens and closes the menu, and that it does. */
	var chip:Shape;
	var menu:Word;
	var closes:Word;

	public function new() {
		super();
		caps = new Shape();
		addChild(caps);
		chip = new Shape();
		addChild(chip);
		menu = Txt.strong(this, 13, TextFormatAlign.CENTER);
		closes = Txt.text(this, 14, TextFormatAlign.LEFT);
		for (i in 0...KEYS) keys.push(Txt.strong(this, 13, TextFormatAlign.CENTER));
		for (i in 0...MOST) words.push(Txt.text(this, 14, TextFormatAlign.LEFT));
	}

	/** Shows it at the right end of the second line. */
	public function press(name:String) {
		chip.graphics.clear();
		menu.visible = closes.visible = name != "";
		if (name == "") return;
		Txt.put(closes, 0, Fit.keyStep + 4, 60, "Menu", Paint.MUTED);
		closes.x = Fit.row - closes.textWidth - 3;
		Txt.put(menu, 0, Fit.keyStep + 4.5, 160, name, 0xFFFFFF);
		var w = Math.max(28, menu.textWidth + 18);
		menu.room = w;
		menu.x = closes.x - 7 - w;
		cap(chip.graphics, menu.x, Fit.keyStep, w, 28);
	}

	/** Lines of `key \t what it does \t key \t ...`. */
	public function show(text:String) {
		if (text == last) return;
		last = text;
		caps.graphics.clear();
		for (k in keys) k.visible = false;
		for (w in words) w.visible = false;
		used = 0;
		var lines = text == null || text == "" ? [] : text.split("\n");
		var n = 0;
		for (i in 0...lines.length) n = line(lines[i].split("\t"), i * Fit.keyStep, n);
	}

	function line(f:Array<String>, y:Float, n:Int):Int {
		var x = 0.0;
		for (i in 0...Std.int(f.length / 2)) {
			if (n < MOST) x = hint(n, x, y, f[i * 2], f[i * 2 + 1]);
			n++;
		}
		return n;
	}

	function hint(n:Int, x:Float, y:Float, key:String, word:String):Float {
		for (k in (Pad.is(key) ? key.split(" ") : [key])) if (used < KEYS) x = one(keys[used++], x, y, k) + 5;
		Txt.put(words[n], x + 3, y + 4, 240, word, Paint.MUTED);
		return x + 3 + words[n].textWidth + 18;
	}

	/** One key; returns where it ends. */
	function one(t:Word, x:Float, y:Float, key:String):Float {
		if (Pad.is(key)) return x + Pad.draw(caps.graphics, t, key, x, y);
		Txt.put(t, x, y + 4.5, 160, key, 0xFFFFFF);
		var w = Math.max(28, t.textWidth + 18);
		t.room = w;
		cap(caps.graphics, x, y, w, 28);
		return x + w;
	}

	/** A key of a keyboard. */
	public static function cap(g:Graphics, x:Float, y:Float, w:Float, h:Float) {
		Paint.box(g, x, y + 1.5, w, h, 9, 0x000000, 0.30);
		Paint.blend(g, x, y, w, h, 9, 0xFFFFFF, 0.20, 0xFFFFFF, 0.11, true);
		Paint.edges(g, x, y, w, h, 9, 1, 0.55, 1, 0);
	}
}

/** Where one is, how many there are, and what is searched for. */
class Head extends Sprite {
	static inline var SEARCH = 27.0;
	static inline var HIGH = 44.0;

	var field:Shape;
	var before:Word;
	var here:Word;
	var counter:Word;
	var glass:Word;
	var search:Word;
	var caret:Shape;
	/** The key that begins a search, at the right end of the field. */
	var cap:Shape;
	var press:Word;
	var last = "";
	var look = -1;
	var typing = false;
	var tick = 0;

	public function new() {
		super();
		field = new Shape();
		addChild(field);
		before = Txt.text(this, 15, TextFormatAlign.LEFT);
		here = Txt.strong(this, 26, TextFormatAlign.LEFT);
		counter = Txt.text(this, 15, TextFormatAlign.RIGHT);
		glass = Txt.icon(this, 18);
		search = Txt.text(this, 17, TextFormatAlign.LEFT);
		cap = new Shape();
		addChild(cap);
		press = Txt.strong(this, 13, TextFormatAlign.CENTER);
		caret = new Shape();
		addChild(caret);
		Paint.box(caret.graphics, 0, 0, 2.5, 22, 1, Paint.PINK, 1);
	}

	/**
	 * `text`: what is searched for, a space if nothing is typed yet; "" with `hint` as the invitation to type, and
	 * behind a tab the key for it; "" for both if there is no search.
	 */
	public function show(path:String, count:String, text:String, hint:String) {
		var has = hint != null && hint != "", f = has ? hint.split("\t") : [""];
		typing = has && text != null && text != "";
		key(has && !typing && f.length > 1 ? f[1] : "");
		counted(count);
		where(path, Fit.row - (count == "" ? 0 : counter.room + 14));
		if (look != (typing ? 2 : (has ? 1 : 0))) box(has);
		glass.visible = search.visible = has;
		caret.visible = typing;
		if (!has) return;
		Txt.put(glass, 14, SEARCH + 12, 28, "a", typing ? Paint.PINK : Paint.MUTED);
		var typed = typing && text != " ";
		Txt.fit(search, 46, SEARCH + 11, Fit.row - 104, typed ? text : f[0], typed ? Paint.TEXT : Paint.MUTED);
		caret.x = typed ? 50 + search.textWidth : 45;
		caret.y = SEARCH + 11;
	}

	function key(name:String) {
		if (name == last) return;
		last = name;
		cap.graphics.clear();
		press.visible = false;
		if (name == "") return;
		if (Pad.is(name)) {
			Pad.draw(cap.graphics, press, name, Fit.row - 38, SEARCH + 8);
			return;
		}
		Txt.put(press, Fit.row - 38, SEARCH + 12.5, 28, name, 0xFFFFFF);
		Hints.cap(cap.graphics, Fit.row - 38, SEARCH + 8, 28, 28);
	}

	function counted(count:String) {
		Txt.put(counter, 0, -3, 200, count, Paint.MUTED);
		var w = counter.textWidth + 5;
		counter.room = w;
		counter.x = Fit.row - w;
	}

	/** The last part of the path stands out; if it all is too long, it loses its beginning. */
	function where(path:String, room:Float) {
		var at = path.lastIndexOf("\u203A"), last = at < 0 ? path : StringTools.ltrim(path.substr(at + 1));
		var way = at < 0 ? "" : path.substr(0, at + 1) + " ";
		Txt.fit(here, -2, -14.5, room, last, Paint.TEXT);
		Txt.put(before, -1, -3, 560, way, Paint.MUTED);
		var free = room - here.textWidth - 12;
		while (way != "" && before.textWidth > free) {
			// Behind the sign that it begins with already, if it lost something before.
			var next = way.indexOf("\u203A", way.charAt(0) == "\u2026" ? 3 : 0);
			way = next < 0 || next + 2 >= way.length ? "" : "\u2026 " + way.substr(next);
			before.text = way;
		}
		here.x = way == "" ? -2 : before.textWidth + 7;
	}

	function box(has:Bool) {
		look = typing ? 2 : (has ? 1 : 0);
		var g = field.graphics;
		g.clear();
		if (!has) return;
		Paint.tray(g, 0, SEARCH, Fit.row, HIGH, HIGH / 2);
		if (typing) Paint.edge(g, 0, SEARCH, Fit.row, HIGH, HIGH / 2, 1.8, 0xFFFFFF, 0.92);
	}

	public function step() {
		tick = (tick + 1) % 30;
		if (typing) caret.visible = tick < 18;
	}
}

/** The rows of settings on their card, and the highlight behind one of them. */
class List extends Sprite {
	var card:Shape;
	var long = 0;
	var rows:Array<RowView> = [];
	var glide:Glide;
	var apart:Float;

	public function new(count:Int, apart:Float) {
		super();
		this.apart = apart;
		card = new Shape();
		addChild(card);
		var under = new Sprite();
		addChild(under);
		glide = new Glide(apart);
		addChild(glide);
		var above = new Sprite();
		addChild(above);
		for (i in 0...count) rows.push(new RowView(under, above, i * apart, apart));
	}

	public function fill(lines:Array<String>, selected:Int, fresh:Bool) {
		visible = lines.length > 0;
		if (long != lines.length) back(lines.length);
		for (i in 0...rows.length) if (i < lines.length) rows[i].show(lines[i], i == selected) else rows[i].hide();
		if (selected >= 0 && selected < lines.length) glide.to(selected * apart, fresh) else glide.visible = false;
	}

	/** The card behind `n` rows. */
	function back(n:Int) {
		long = n;
		var g = card.graphics;
		g.clear();
		if (n == 0) return;
		Paint.sheet(g, 0, 0, Fit.row, n * apart, 24);
	}

	public function step() {
		if (visible) glide.step();
	}
}

/** The panel on the left. */
class Panel extends Sprite {
	static inline var IN = 24.0;
	static inline var ROUND = 38.0;

	var flow:Flow;
	var short:List;
	var grid:Grid;
	var title:Title;
	var tabs:Tabs;
	var top:Head;
	var list:Sprite;
	var bar:Shape;
	var about:Word;
	var hints:Hints;
	/** Made when it is needed first. */
	var letters:Board;
	var lastPage = -1;
	var slide = 0.0;
	/** Where it comes from: from the right (1) or the left (-1). */
	var from = 1;
	var first = 0;
	var listY = 0.0;

	public function new() {
		super();
		x = Fit.left;
		y = Fit.gap;
		scaleX = scaleY = Fit.zoom;
		var s = new Shape();
		addChild(s);
		Paint.glass(s.graphics, 0, 0, Fit.w, Fit.h, ROUND);
		flow = new Flow(Fit.w, Fit.h, ROUND, 0);
		addChild(flow);
		s = new Shape();
		addChild(s);
		Paint.gloss(s.graphics, 0, 0, Fit.w, Fit.h, ROUND);
		title = add(new Title(), IN, Fit.title);
		tabs = add(new Tabs(), IN, Fit.tabs);
		top = add(new Head(), IN, Fit.head);
		makeList();
		about = Txt.lines(this, 16, 46);
		hints = add(new Hints(), IN, Fit.keys);
	}

	function add<T:Sprite>(s:T, x:Float, y:Float):T {
		s.x = x;
		s.y = y;
		addChild(s);
		return s;
	}

	function makeList() {
		list = add(new Sprite(), IN, 0);
		short = new List(Fit.rows, Fit.step);
		list.addChild(short);
		grid = new Grid();
		list.addChild(grid);
		bar = new Shape();
		list.addChild(bar);
	}

	public function head(tab:Int, path:String, count:String, text:String, hint:String, jump:Bool) {
		tabs.show(tab, jump);
		top.show(path, count, text, hint);
		listY = Fit.head + (hint != null && hint != "" ? 85 : 36);
	}

	/** The menu opens. */
	public function begin() {
		title.begin();
	}

	public function key(name:String) {
		hints.press(name == null ? "" : name);
	}

	/** See `Main.wf_board`. */
	public function board(at:Int) {
		if (at < 0) {
			if (letters != null) letters.visible = false;
			return;
		}
		if (letters == null) {
			letters = add(new Board(), IN, Fit.board);
			letters.visible = false;
		}
		letters.to(at);
	}

	/** See `Main.wf_rows`. */
	public function fill(text:String, selected:Int, top:Int, count:Int, page:Int, icons:Bool) {
		var lines = text == null || text == "" ? [] : text.split("\n");
		var fresh = page != lastPage, turned = !fresh && icons && top != first;
		if (fresh || turned) slide = 1;
		from = turned && top < first ? -1 : 1;
		lastPage = page;
		first = top;
		if (icons) short.fill([], -1, fresh) else grid.fill([], -1, fresh);
		if (icons) grid.fill(lines, selected, fresh || turned) else short.fill(lines, selected, fresh);
		bar.graphics.clear();
		// The letters take the place of half of the icons.
		var per = letters != null && letters.visible ? Fit.cells >> 1 : Fit.cells;
		if (icons) dots(Std.int(top / per), Math.ceil(count / per)) else scrollbar(top, count);
		place();
	}

	/** Takes the rows away, and with them their photos. */
	public function empty() {
		short.fill([], -1, true);
		grid.fill([], -1, true);
	}

	/** Beside the rows. */
	function scrollbar(top:Int, count:Int) {
		if (count <= Fit.rows) return;
		var all = Fit.rows * Fit.step - 16, h = Math.max(36, all * Fit.rows / count);
		Paint.box(bar.graphics, Fit.row + 8, 8 + (all - h) * top / (count - Fit.rows), 4, h, 2, 0xFFFFFF, 0.55);
	}

	/** Below the icons: a dot for every page. If there are many, only those around the current one, smaller and smaller. */
	function dots(at:Int, of:Int) {
		if (of < 2) return;
		var most = 9, n = of < most ? of : most, start = Std.int(Math.max(0, Math.min(of - n, at - (most >> 1))));
		for (i in 0...n) {
			var k = start + i, ends = (i == 0 && start > 0) || (i == n - 1 && k < of - 1), near = (i == 1 && start > 0) || (i == n - 2 && k < of - 2);
			var r = k == at ? 4.4 : (ends ? 2.0 : (near ? 3.0 : 3.9)), x = Fit.row / 2 + (i - (n - 1) / 2) * 17, y = Fit.dots - listY;
			Paint.box(bar.graphics, x - r, y - r, 2 * r, 2 * r, r, 0xFFFFFF, k == at ? 1 : 0.42);
		}
	}

	public function foot(text:String, keys:String) {
		Txt.put(about, IN, Fit.about, Fit.row, text, Paint.SOFT);
		hints.show(keys);
	}

	function place() {
		list.y = listY;
		list.x = IN + from * slide * 34;
		list.alpha = 1 - slide * 0.85;
	}

	public function step() {
		flow.step();
		title.step();
		tabs.step();
		top.step();
		short.step();
		grid.step();
		if (letters != null) letters.step();
		if (slide > 0) {
			slide = slide < 0.04 ? 0 : slide * 0.72;
			place();
		}
	}
}
