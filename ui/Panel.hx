import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFormatAlign;
import Art;
import Rows;
import Title;

/** The line of tabs. */
class Tabs extends Sprite {
	static var NAMES = ["Wardrobe", "Brands", "Characters", "Skin & Body", "Settings"];
	static var ICONS = ["hanger", "label", "person", "biceps", "gear"];
	static var DIM = [0xB9BBC8, 0xAEB0BE, 0x9C9CAA, 0x666674, 0x3C3C48, -1];
	static var LIT = [0xFFFFFF, 0xF2ECFF, 0xE0E0EC, 0xB0B0C0, 0x50505C, 0x1A0F33];
	static inline var STEP = 118.4;
	static inline var H = 58.0;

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
		Paint.box(tray.graphics, 0, 0, RowView.W, H, 18, 0x000000, 0.26);
		Paint.edge(tray.graphics, 0, 0, RowView.W, H, 18, 1, 0xFFFFFF, 0.07);
		bar = new Shape();
		addChild(bar);
		Paint.lens(bar.graphics, 4, 4, STEP - 8, H - 8, 14);
		for (i in 0...NAMES.length) tab(i);
	}

	function tab(i:Int) {
		dim.push(picture(i, DIM));
		bright.push(picture(i, LIT));
		bright[i].visible = false;
		var t = Txt.strong(this, 12, TextFormatAlign.CENTER);
		Txt.put(t, i * STEP - 6, 33, STEP + 12, NAMES[i], Paint.MUTED);
		names.push(t);
	}

	function picture(i:Int, colors:Array<Int>):Shape {
		var s = new Shape();
		s.x = i * STEP + STEP / 2 - 14;
		s.y = 6;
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
		var w = Math.max(28, keys[n].textWidth + 18), g = caps.graphics;
		keys[n].width = w;
		cap(g, x, y, w, 28);
		Txt.put(words[n], x + w + 8, y + 4, 240, word, Paint.MUTED);
		return x + w + 8 + words[n].textWidth + 20;
	}

	/** A key of a keyboard. */
	public static function cap(g:Graphics, x:Float, y:Float, w:Float, h:Float) {
		Paint.box(g, x, y + 1.5, w, h, 8, 0x000000, 0.35);
		Paint.blend(g, x, y, w, h, 8, 0xFFFFFF, 0.20, 0xFFFFFF, 0.10, true);
		Paint.rim(g, x, y, w, h, 8, 1, 0.42, 0.10, 0.10);
	}
}

/** Where one is, how many there are, and what is searched for. */
class Head extends Sprite {
	static inline var SEARCH = 28.0;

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
		field = new Shape();
		addChild(field);
		before = Txt.text(this, 15, TextFormatAlign.LEFT);
		here = Txt.strong(this, 23, TextFormatAlign.LEFT);
		counter = Txt.text(this, 15, TextFormatAlign.RIGHT);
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
		Txt.put(counter, 0, -3, 200, count, Paint.MUTED);
		var w = counter.textWidth + 5;
		counter.width = w;
		counter.x = RowView.W - w;
	}

	/** The last part of the path stands out; if it all is too long, it loses its beginning. */
	function where(path:String, room:Float) {
		var at = path.lastIndexOf("\u203A"), last = at < 0 ? path : StringTools.ltrim(path.substr(at + 1));
		var way = at < 0 ? "" : path.substr(0, at + 1) + " ";
		Txt.fit(here, -2, -11, room, last, Paint.TEXT);
		Txt.put(before, -1, -3, 560, way, Paint.MUTED);
		var free = room - here.textWidth - 12;
		while (way != "" && before.textWidth > free) {
			var next = way.indexOf("\u203A", 2);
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
		Paint.box(g, 0, SEARCH, RowView.W, 42, 13, 0xFFFFFF, 0.10);
		if (typing) Paint.dawnEdge(g, 0, SEARCH, RowView.W, 42, 13, 1.8, 1);
	}

	public function step() {
		tick = (tick + 1) % 30;
		if (typing) caret.visible = tick < 18;
	}
}

/** The rows of one kind on one card, and the highlight behind one of them. */
class List extends Sprite {
	var card:Shape;
	var long = 0;
	var rows:Array<RowView> = [];
	var glide:Glide;
	var apart:Float;

	public function new(count:Int, apart:Float, tall:Bool) {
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
		for (i in 0...count) rows.push(new RowView(under, above, i * apart, apart, tall));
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
		Paint.box(g, 0, 0, RowView.W, n * apart, 20, 0xFFFFFF, 0.075);
		Paint.rim(g, 0, 0, RowView.W, n * apart, 20, 1, 0.16, 0.05, 0.05);
	}

	public function step() {
		if (visible) glide.step();
	}
}

/** The panel on the left. */
class Panel extends Sprite {
	public static inline var X = 44.0;
	public static inline var Y = 40.0;
	static inline var W = 640.0;
	static inline var H = 1000.0;
	static inline var IN = 24.0;
	/** The rows on the screen and how far apart they are; those with a photo are fewer and higher. */
	static inline var ROWS = 11;
	static inline var STEP = 52.0;
	static inline var TALL_ROWS = 8;
	static inline var TALL_STEP = 71.5;

	var short:List;
	var tall:List;
	var title:Title;
	var tabs:Tabs;
	var top:Head;
	var list:Sprite;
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
		Paint.glass(s.graphics, 0, 0, W, H, 34);
		Paint.blend(s.graphics, IN, 899, RowView.W, 1.5, 0.7, 0xFFFFFF, 0.10, 0xFFFFFF, 0.10, false);
		title = add(new Title(), IN - 2, 10);
		tabs = add(new Tabs(), IN, 78);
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
		short = new List(ROWS, STEP, false);
		list.addChild(short);
		tall = new List(TALL_ROWS, TALL_STEP, true);
		list.addChild(tall);
		bar = new Shape();
		list.addChild(bar);
	}

	public function head(tab:Int, path:String, count:String, text:String, hint:String, jump:Bool) {
		tabs.show(tab, jump);
		top.show(path, count, text, hint);
		listY = hint != null && hint != "" ? 232 : 186;
	}

	/** The menu opens. */
	public function begin() {
		title.begin();
	}

	public function key(name:String) {
		title.press(name == null ? "" : name);
	}

	/** See `Main.wf_rows`. */
	public function fill(text:String, selected:Int, top:Int, count:Int, page:Int, photos:Bool) {
		var lines = text == null || text == "" ? [] : text.split("\n");
		var fresh = page != lastPage;
		if (fresh) slide = 1;
		lastPage = page;
		(photos ? short : tall).fill([], -1, fresh);
		(photos ? tall : short).fill(lines, selected, fresh);
		scrollbar(top, count, photos ? TALL_ROWS : ROWS);
		place();
	}

	/** Takes the rows away, and with them their photos. */
	public function empty() {
		short.fill([], -1, true);
		tall.fill([], -1, true);
	}

	function scrollbar(top:Int, count:Int, rows:Int) {
		var g = bar.graphics;
		g.clear();
		if (count <= rows) return;
		var all = ROWS * STEP - 16;
		var h = Math.max(36, all * rows / count);
		Paint.box(g, RowView.W + 8, 8 + (all - h) * top / (count - rows), 4, h, 2, 0xFFFFFF, 0.55);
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
		short.step();
		tall.step();
		if (slide > 0) {
			slide = slide < 0.04 ? 0 : slide * 0.72;
			place();
		}
	}
}
