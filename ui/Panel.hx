import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFormatAlign;
import Art;
import Rows;

/** The name of the mod: glass letters, drawn from their outlines so that nothing gets cut off. */
class Title extends Sprite {
	var chip:Shape;
	var key:TextField;

	public function new() {
		super();
		var art = new Shape();
		addChild(art);
		var g = art.graphics;
		write(g, Logo.PLAIN, [0xFFFFFF, 0xFFE3F4, 0xD9F3FF]);
		write(g, Logo.SCRIPT, [0xFF4FB8, 0xC77DFF, 0x3FD0FF]);
		chip = new Shape();
		addChild(chip);
		key = Txt.strong(this, 13, TextFormatAlign.CENTER);
	}

	/** The key that opens and closes the menu. */
	public function press(name:String) {
		var w = 46.0;
		if (name.length > 3) w += (name.length - 3) * 9;
		chip.graphics.clear();
		if (name != "") Paint.lens(chip.graphics, RowView.W - w, 11, w, 30, 15);
		Txt.put(key, RowView.W - w, 16, w, name, Paint.TEXT);
	}

	/** One word: its shadow, its colors, then the light on the upper half of the letters. */
	static function write(g:Graphics, word:Array<Array<Array<Float>>>, colors:Array<UInt>) {
		var left = 9999.0, right = 0.0, top = 9999.0, low = 0.0;
		for (letter in word) for (c in letter) {
			var i = 0;
			while (i < c.length) {
				left = Math.min(left, c[i]);
				right = Math.max(right, c[i]);
				top = Math.min(top, c[i + 1]);
				low = Math.max(low, c[i + 1]);
				i += 2;
			}
		}
		for (letter in word) {
			g.beginFill(0x12041F, 0.55);
			trace_(g, letter, 1.5, 2.5);
		}
		for (letter in word) {
			Paint.pour(g, left, top, right - left, low - top, colors, [1, 1, 1], [0, 128, 255], false);
			trace_(g, letter, 0, 0);
		}
		for (letter in word) {
			Paint.pour(g, left, top, right - left, low - top, [0xFFFFFF, 0xFFFFFF, 0xFFFFFF], [0.75, 0.25, 0], [0, 105, 150], true);
			trace_(g, letter, 0, 0);
		}
	}

	static function trace_(g:Graphics, letter:Array<Array<Float>>, dx:Float, dy:Float) {
		for (c in letter) {
			g.moveTo(c[0] + dx, c[1] + dy);
			var i = 2;
			while (i < c.length) {
				g.lineTo(c[i] + dx, c[i + 1] + dy);
				i += 2;
			}
			g.lineTo(c[0] + dx, c[1] + dy);
		}
		g.endFill();
	}

	public function step() {}
}

/** The line of tabs. */
class Tabs extends Sprite {
	static var NAMES = ["Wardrobe", "Brands", "Characters", "Skin & Body", "Settings"];
	static var ICONS = ["hanger", "label", "person", "biceps", "gear"];
	static var DIM = [0xD8D8E0, 0xC2C2CE, 0x9C9CAA, 0x666674, 0x3C3C48, -1];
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
		Paint.box(tray.graphics, 0, 0, RowView.W, H, H / 2, 0x000000, 0.34);
		Paint.edge(tray.graphics, 0, 0, RowView.W, H, H / 2, 1, 0xFFFFFF, 0.08);
		bar = new Shape();
		addChild(bar);
		gel(bar.graphics);
		for (i in 0...NAMES.length) tab(i);
	}

	static function gel(g:Graphics) {
		var w = STEP - 6, h = H - 6;
		Paint.lens(g, 3, 3, w, h, h / 2);
	}

	function tab(i:Int) {
		dim.push(picture(i, DIM));
		bright.push(picture(i, Paint.tones(0x3FA9F5)));
		bright[i].visible = false;
		var t = Txt.strong(this, 12, TextFormatAlign.CENTER);
		Txt.put(t, i * STEP - 6, 36, STEP + 12, NAMES[i], Paint.MUTED);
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
		Paint.box(g, x, y, w, 28, 14, 0xFFFFFF, 0.11);
		Paint.edge(g, x, y, w, 28, 14, 1, 0xFFFFFF, 0.18);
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
		Paint.box(g, 0, SEARCH, RowView.W, 42, 21, 0x000000, 0.36);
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
		Paint.glass(s.graphics, 0, 0, W, H, 40);
		Paint.blend(s.graphics, IN, 899, RowView.W, 1.5, 0.7, 0xFFFFFF, 0.10, 0xFFFFFF, 0.10, false);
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

	public function key(name:String) {
		title.press(name == null ? "" : name);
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
