import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFormatAlign;
import Art;
import Rows;

/** The name of the mod: chrome, and a signature across its end. */
class Title extends Sprite {
	static inline var SIZE = 34.0;
	static inline var SIGN = 43.0;
	/** Sky, horizon, ground, as in all chrome. */
	static var CHROME:Array<UInt> = [0xFFFFFF, 0xD5E4FF, 0x8E9CCC, 0x3E4374, 0xA89BE8, 0xFFC9EF, 0xFFFFFF];
	static var STOPS = [0, 62, 122, 134, 170, 214, 255];
	static var FULL = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
	/** Where the stars are, and how large. */
	static var STARS = [[8.0, 12.0, 12.0], [262.0, 10.0, 15.0], [372.0, 20.0, 10.0], [150.0, 50.0, 8.0]];

	var stars:Array<Shape> = [];
	var tick = 0;

	public function new() {
		super();
		var s = new Shape();
		addChild(s);
		chrome(s.graphics);
		signature(s.graphics);
		globe(s.graphics, 562, 32);
		for (at in STARS) star(at);
	}

	static function chrome(g:Graphics) {
		for (d in [[0.0, 3.0], [-1.6, 0.0], [1.6, 0.0], [0.0, -1.6], [0.0, 1.6]]) Art.word(g, false, d[0], 5 + d[1], SIZE, edge);
		Art.word(g, false, 0, 5, SIZE, metal);
	}

	static function edge(g:Graphics) {
		g.beginFill(0x2A1A5E, 0.9);
	}

	static function metal(g:Graphics) {
		// From the top of the letters to the line they stand on.
		Paint.pour(g, 0, 5 + SIZE * 0.28, 100, SIZE * 0.72, CHROME, FULL, STOPS, true);
	}

	static function signature(g:Graphics) {
		for (d in [[-2.2, 0.0], [2.2, 0.0], [0.0, -2.2], [0.0, 2.2]]) Art.word(g, true, 243 + d[0], 10 + d[1], SIGN, glow);
		Art.word(g, true, 244.5, 12, SIGN, shade);
		Art.word(g, true, 243, 10, SIGN, ink);
	}

	static function glow(g:Graphics) {
		g.beginFill(0xFF3EA5, 0.22);
	}

	static function shade(g:Graphics) {
		g.beginFill(0x4A0B3A, 0.85);
	}

	static function ink(g:Graphics) {
		g.beginFill(0xFF6FBD, 1);
	}

	static function globe(g:Graphics, x:Float, y:Float) {
		for (a in [23.0, 15.0, 6.0]) Paint.orbit(g, x, y, a, 23, 1.3, 0xC9B8FF, 0.65);
		Paint.box(g, x - 23, y - 0.6, 46, 1.2, 0.5, 0xC9B8FF, 0.65);
		Paint.box(g, x - 19.5, y - 12, 39, 1.2, 0.5, 0xC9B8FF, 0.5);
		Paint.box(g, x - 19.5, y + 11, 39, 1.2, 0.5, 0xC9B8FF, 0.5);
		Paint.orbit(g, x, y, 34, 8, 1.5, 0xFF8FD0, 0.9);
	}

	function star(at:Array<Float>) {
		var s = new Shape();
		s.x = at[0];
		s.y = at[1];
		s.alpha = 0;
		addChild(s);
		Paint.star(s.graphics, at[2], 0xFFFFFF, 1);
		stars.push(s);
	}

	public function step() {
		tick = (tick + 1) % 240;
		for (i in 0...stars.length) stars[i].alpha = Paint.twinkle(((tick + i * 60) % 240) / 240);
	}
}

/** The line of tabs. */
class Tabs extends Sprite {
	static var NAMES = ["WARDROBE", "BRANDS", "CHARACTERS", "SKIN & BODY", "SETTINGS"];
	static var ICONS = ["hanger", "label", "person", "biceps", "gear"];
	static var DIM = [0xCFC8EA, 0xB9B1DA, 0x9790BC, 0x615988, 0x3A3260, -1];
	static inline var STEP = 118.4;
	static inline var H = 62.0;

	var names:Array<TextField> = [];
	var dim:Array<Shape> = [];
	var bright:Array<Shape> = [];
	var bar:Shape;
	var goal = 0.0;
	var now = -1;

	public function new() {
		super();
		var tray = new Shape();
		addChild(tray);
		Paint.box(tray.graphics, 0, 0, RowView.W, H, 19, 0x05030D, 0.35);
		Paint.edge(tray.graphics, 0, 0, RowView.W, H, 19, 1.2, 0xFFFFFF, 0.10);
		bar = new Shape();
		addChild(bar);
		gel(bar.graphics);
		for (i in 0...NAMES.length) tab(i);
	}

	static function gel(g:Graphics) {
		var w = STEP - 6, h = H - 6;
		Paint.box(g, 1, 2, w + 4, h + 5, 18, 0xF0468C, 0.28);
		Paint.pour(g, 3, 3, w, h, [0xFF7CC4, 0xF0468C, 0x9A5CF4, 0x8B7CFF], [1, 1, 1, 1], [0, 90, 200, 255], false);
		Paint.shape(g, 3, 3, w, h, 16);
		Paint.blend(g, 6, 5, w - 6, h * 0.42, 11, 0xFFFFFF, 0.58, 0xFFFFFF, 0.10, true);
		Paint.edge(g, 3, 3, w, h, 16, 1.3, 0xFFFFFF, 0.55);
	}

	function tab(i:Int) {
		dim.push(picture(i, DIM));
		bright.push(picture(i, Paint.tones(0xB24BD0)));
		bright[i].visible = false;
		var t = Txt.caps(this, 11, TextFormatAlign.CENTER);
		Txt.put(t, i * STEP - 6, 34.5, STEP + 12, NAMES[i], 0x9D95BF);
		names.push(t);
	}

	function picture(i:Int, colors:Array<Int>):Shape {
		var s = new Shape();
		s.x = i * STEP + STEP / 2 - 14;
		s.y = 8;
		addChild(s);
		Art.draw(s.graphics, ICONS[i], 0, 0, 28, colors);
		return s;
	}

	public function show(tab:Int, jump:Bool) {
		goal = tab * STEP;
		if (jump) bar.x = goal;
		if (tab == now) return;
		now = tab;
		for (i in 0...names.length) {
			names[i].textColor = i == tab ? 0xFFFFFF : 0x9D95BF;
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

	var caps:Shape;
	var keys:Array<TextField> = [];
	var words:Array<TextField> = [];
	var last = "";

	public function new() {
		super();
		caps = new Shape();
		addChild(caps);
		for (i in 0...MOST) {
			keys.push(Txt.strong(this, 13, TextFormatAlign.CENTER));
			words.push(Txt.text(this, 14, TextFormatAlign.LEFT));
		}
	}

	/** Lines of `key \t what it does \t key \t ...`. */
	public function show(text:String) {
		if (text == last) return;
		last = text;
		caps.graphics.clear();
		for (i in 0...MOST) keys[i].visible = words[i].visible = false;
		var lines = text == null || text == "" ? [] : text.split("\n");
		var n = 0;
		for (i in 0...lines.length) n = line(lines[i].split("\t"), i * 35, n);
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
		Txt.put(keys[n], x, y + 4.5, 160, key, 0xFFFFFF);
		var w = Math.max(28, keys[n].textWidth + 20), g = caps.graphics;
		keys[n].width = w;
		Paint.box(g, x, y + 2, w, 27, 9, 0x05030D, 0.5);
		Paint.blend(g, x, y, w, 27, 9, 0x6F62A8, 0.95, 0x3A3167, 0.95, true);
		Paint.blend(g, x + 2, y + 1.5, w - 4, 11, 5, 0xFFFFFF, 0.28, 0xFFFFFF, 0.05, true);
		Txt.put(words[n], x + w + 8, y + 4, 240, word, Paint.MUTED);
		return x + w + 8 + words[n].textWidth + 20;
	}
}

/** Where one is, how many there are, and what is searched for. */
class Head extends Sprite {
	static inline var SEARCH = 28.0;

	var chip:Shape;
	var field:Shape;
	var before:TextField;
	var here:TextField;
	var counter:TextField;
	var glass:TextField;
	var search:TextField;
	var caret:Shape;
	var look = -1;
	var typing = false;
	var tick = 0;

	public function new() {
		super();
		chip = new Shape();
		addChild(chip);
		field = new Shape();
		addChild(field);
		before = Txt.text(this, 15, TextFormatAlign.LEFT);
		here = Txt.strong(this, 19, TextFormatAlign.LEFT);
		counter = Txt.strong(this, 14, TextFormatAlign.CENTER);
		glass = Txt.icon(this, 18);
		search = Txt.text(this, 17, TextFormatAlign.LEFT);
		caret = new Shape();
		addChild(caret);
		Paint.box(caret.graphics, 0, 0, 2.5, 22, 1, Paint.PINK, 1);
	}

	/** `text`: what is searched for; "" with `hint` as the invitation to type; "" for both if there is no search. */
	public function show(path:String, count:String, text:String, hint:String) {
		var has = hint != null && hint != "";
		typing = has && text != null && text != "";
		counted(count);
		where(path, RowView.W - (count == "" ? 0 : counter.width + 14));
		if (look != (typing ? 2 : (has ? 1 : 0))) box(has);
		glass.visible = search.visible = has;
		caret.visible = typing;
		if (!has) return;
		Txt.put(glass, 12, SEARCH + 11, 28, "a", typing ? Paint.PINK : Paint.MUTED);
		Txt.fit(search, 44, SEARCH + 10, 530, typing ? text : hint, typing ? Paint.TEXT : Paint.MUTED);
		caret.x = 48 + search.textWidth;
		caret.y = SEARCH + 11;
	}

	function counted(count:String) {
		chip.graphics.clear();
		Txt.put(counter, 0, -3, 200, count, Paint.SOFT);
		var w = counter.textWidth + 24;
		counter.width = w;
		counter.x = RowView.W - w;
		if (count == "") return;
		Paint.box(chip.graphics, RowView.W - w, -5, w, 26, 13, 0xFFFFFF, 0.09);
		Paint.edge(chip.graphics, RowView.W - w, -5, w, 26, 13, 1.1, 0xFFFFFF, 0.14);
	}

	/** The last part of the path stands out; if it all is too long, it loses its beginning. */
	function where(path:String, room:Float) {
		var at = path.lastIndexOf("\u203A"), last = at < 0 ? path : StringTools.ltrim(path.substr(at + 1));
		var way = at < 0 ? "" : path.substr(0, at + 1) + " ";
		Txt.fit(here, 0, -7, room, last, Paint.TEXT);
		Txt.put(before, 0, -3, 560, way, Paint.MUTED);
		var free = room - here.textWidth - 12;
		while (way != "" && before.textWidth > free) {
			var next = way.indexOf("\u203A", 2);
			way = next < 0 || next + 2 >= way.length ? "" : "\u2026 " + way.substr(next);
			before.text = way;
		}
		here.x = way == "" ? 0 : before.textWidth + 9;
	}

	function box(has:Bool) {
		look = typing ? 2 : (has ? 1 : 0);
		var g = field.graphics;
		g.clear();
		if (!has) return;
		Paint.box(g, 0, SEARCH, RowView.W, 42, 21, 0x05030D, 0.40);
		if (typing) Paint.holoEdge(g, 0, SEARCH, RowView.W, 42, 21, 2, 1) else Paint.edge(g, 0, SEARCH, RowView.W, 42, 21, 1.2, 0xFFFFFF, 0.13);
	}

	public function step() {
		tick = (tick + 1) % 30;
		if (typing) caret.visible = tick < 18;
	}
}

/** The panel on the left. */
class Panel extends Sprite {
	public static inline var X = 44.0;
	public static inline var Y = 40.0;
	static inline var W = 640.0;
	static inline var H = 1000.0;
	static inline var IN = 24.0;
	static inline var ROWS = 11;
	static inline var STEP = 52.0;

	var rows:Array<RowView> = [];
	var title:Title;
	var tabs:Tabs;
	var top:Head;
	var list:Sprite;
	var glide:Glide;
	var bar:Shape;
	var about:TextField;
	var hints:Hints;
	var lastPage = -1;
	var slide = 0.0;
	var listY = 0.0;

	public function new() {
		super();
		x = X;
		y = Y;
		var s = new Shape();
		addChild(s);
		Paint.glass(s.graphics, 0, 0, W, H, 30);
		Paint.blend(s.graphics, IN, 899, RowView.W, 1.5, 0.7, Paint.PINK, 0.55, Paint.VIOLET, 0.55, false);
		title = add(new Title(), IN - 2, 14);
		tabs = add(new Tabs(), IN, 74);
		top = add(new Head(), IN, 152);
		makeList();
		about = Txt.lines(this, 16, 86);
		hints = add(new Hints(), IN, 914);
	}

	function add<T:Sprite>(s:T, x:Float, y:Float):T {
		s.x = x;
		s.y = y;
		addChild(s);
		return s;
	}

	function makeList() {
		list = add(new Sprite(), IN, 0);
		var under = new Sprite();
		list.addChild(under);
		glide = new Glide();
		list.addChild(glide);
		var above = new Sprite();
		list.addChild(above);
		for (i in 0...ROWS) rows.push(new RowView(under, above, i * STEP));
		bar = new Shape();
		list.addChild(bar);
	}

	public function head(tab:Int, path:String, count:String, text:String, hint:String, jump:Bool) {
		tabs.show(tab, jump);
		top.show(path, count, text, hint);
		listY = hint != null && hint != "" ? 232 : 186;
	}

	/** See `Main.wf_rows`. */
	public function fill(text:String, selected:Int, top:Int, count:Int, page:Int) {
		var lines = text == null || text == "" ? [] : text.split("\n");
		var fresh = page != lastPage;
		if (fresh) slide = 1;
		lastPage = page;
		for (i in 0...ROWS) if (i < lines.length) rows[i].show(lines[i], i == selected) else rows[i].hide();
		if (selected >= 0 && selected < lines.length) glide.to(selected * STEP, fresh) else glide.visible = false;
		scrollbar(top, count);
		place();
	}

	function scrollbar(top:Int, count:Int) {
		var g = bar.graphics;
		g.clear();
		if (count <= ROWS) return;
		var all = ROWS * STEP - 4;
		var h = Math.max(36, all * ROWS / count);
		Paint.box(g, RowView.W + 7, 0, 5, all, 2.5, 0xFFFFFF, 0.10);
		Paint.holo(g, RowView.W + 7, (all - h) * top / (count - ROWS), 5, h, 2.5, true);
	}

	public function foot(text:String, keys:String) {
		Txt.put(about, IN, 813, RowView.W, text, Paint.SOFT);
		hints.show(keys);
	}

	function place() {
		list.y = listY;
		list.x = IN + slide * 22;
		list.alpha = 1 - slide * 0.85;
	}

	public function step() {
		title.step();
		tabs.step();
		top.step();
		glide.step();
		if (slide > 0) {
			slide = slide < 0.04 ? 0 : slide * 0.72;
			place();
		}
	}
}
