import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextField;

/** Draws the pictures and the title. How they are written down is in make_art.py. */
class Art {
	static inline var FIRST = 35;
	static inline var BASE = 57;
	static inline var MOST = 3248;
	static inline var LETTER_A = 97;
	static inline var SHADOW = 25;

	/** The colors of the buttons. */
	static var FLAVORS = [0xF0468C, 0x8A5CF0, 0x4C8DF5, 0x12AFC6, 0x3FBF7A, 0xFF8436, 0x6E7599, 0xE9A91C, 0xE5484D];

	/** Every shape by the name of its picture. */
	static var shapes:Dynamic;

	static function read() {
		shapes = {};
		for (part in ArtData.ALL) {
			for (line in part.split("\n")) {
				var at = line.indexOf("|");
				Reflect.setField(shapes, line.substr(0, at), line.substr(at + 1));
			}
		}
	}

	static function find(name:String):String {
		if (shapes == null) read();
		var d:Dynamic = Reflect.field(shapes, name);
		return d == null ? "" : d;
	}

	/** `colors`: the tones from light to dark, and the shadow (-1 for none). */
	public static function draw(g:Graphics, name:String, x:Float, y:Float, size:Float, colors:Array<Int>) {
		var d = find(name), at = 0;
		while (at < d.length) at = next(g, d, at, x, y, size, colors);
	}

	/** Draws the shape at `at`; returns where the next one starts. */
	static function next(g:Graphics, d:String, at:Int, x:Float, y:Float, size:Float, colors:Array<Int>):Int {
		var tone = StringTools.fastCodeAt(d, at) - LETTER_A, end = at + 1;
		while (end < d.length && StringTools.fastCodeAt(d, end) < LETTER_A) end += 4;
		if (tone < SHADOW) {
			g.beginFill(colors[tone], 1);
			outline(g, d, at + 1, end, x, y, size / MOST);
		} else if (colors[5] >= 0) {
			g.beginFill(colors[5], 0.45);
			outline(g, d, at + 1, end, x, y + size * 0.045, size / MOST);
		}
		return end;
	}

	static function outline(g:Graphics, d:String, from:Int, to:Int, x:Float, y:Float, k:Float) {
		g.moveTo(x + number(d, from) * k, y + number(d, from + 2) * k);
		var i = from + 4;
		while (i < to) {
			g.lineTo(x + number(d, i) * k, y + number(d, i + 2) * k);
			i += 4;
		}
		g.endFill();
	}

	static inline function number(d:String, at:Int):Int {
		return (StringTools.fastCodeAt(d, at) - FIRST) * BASE + StringTools.fastCodeAt(d, at + 1) - FIRST;
	}

	/** A picture on its button, 36 x 36: `name:color` for a thing, `@number` for a brand. */
	public static function button(g:Graphics, key:String) {
		var brand = key.charAt(0) == "@", at = key.indexOf(":");
		var color = brand ? Brand.color(key) : FLAVORS[Std.parseInt(key.substr(at + 1))];
		Paint.gel(g, 0, 0, 36, 36, 11, color);
		draw(g, brand ? Brand.picture(key) : key.substr(0, at), 5.5, 5, 25, Paint.tones(color));
	}

	/** The letters of the title from `x` on, `size` high; `second`: those of the other word. */
	public static function word(g:Graphics, second:Bool, x:Float, y:Float, size:Float, fill:Graphics->Void) {
		var lines = ArtData.LOGO.split("\n"), other = false;
		for (line in lines) {
			if (line == "-") other = true;
			else if (other == second) letter(g, line, x, y, size, fill);
		}
	}

	static function letter(g:Graphics, line:String, x:Float, y:Float, size:Float, fill:Graphics->Void) {
		var bar = line.indexOf("|"), place = line.substr(0, bar).split(","), d = line.substr(bar + 1), at = 0;
		var from = x + Std.parseFloat(place[0]) * size, top = y + Std.parseFloat(place[1]) * size;
		while (at < d.length) {
			var end = at + 1;
			while (end < d.length && StringTools.fastCodeAt(d, end) < LETTER_A) end += 4;
			fill(g);
			outline(g, d, at + 1, end, from - size * 0.25, top, size * 1.5 / MOST);
			at = end;
		}
	}
}

/** Shows one picture at a time. Drawn ones are kept for whoever shows the same one next. */
class Stamp extends Sprite {
	/** The drawn ones that nobody shows now, by their key. */
	static var free:Dynamic = {};

	var key = "";
	var now:Shape;

	public function show(k:String) {
		if (k == key) return;
		if (now != null) put();
		key = k;
		if (k == "") return;
		var idle:Array<Shape> = Reflect.field(free, k);
		now = idle != null && idle.length > 0 ? idle.pop() : drawn(k);
		addChild(now);
	}

	function put() {
		removeChild(now);
		var idle:Array<Shape> = Reflect.field(free, key);
		if (idle == null) Reflect.setField(free, key, [now]) else idle.push(now);
		now = null;
	}

	static function drawn(k:String):Shape {
		var s = new Shape();
		Art.button(s.graphics, k);
		return s;
	}
}

/** The brands: how each one writes its name, its picture and its color. `key`: `@` and its number. */
class Brand {
	static var rows:Array<String>;

	static function row(key:String):Array<String> {
		if (rows == null) rows = BrandData.ALL.split("\n");
		var n = Std.parseInt(key.substr(1));
		return rows[n < rows.length ? n : 0].split("|");
	}

	public static function picture(key:String):String {
		return row(key)[1];
	}

	public static function color(key:String):Int {
		return Std.parseInt("0x" + row(key)[2]);
	}

	/** Writes the name from `x` on, with its middle at `y`, `scale` times as large as in a list if there is `room`. */
	public static function write(t:TextField, key:String, x:Float, y:Float, room:Float, scale:Float, color:Int) {
		var f = row(key), size = Std.parseFloat(f[3]) * scale;
		var left = Std.parseFloat(f[4]) / 1000, top = Std.parseFloat(f[5]) / 1000, right = Std.parseFloat(f[6]) / 1000, low = Std.parseFloat(f[7]) / 1000;
		size = Math.min(size, room / (right - left));
		// Its letters are always written in one size, and the whole of it made larger or smaller.
		var k = size / Txt.LOGO;
		Txt.put(t, x - left * size - 2 * k, y - (top + low) / 2 * size - BrandData.ABOVE * size - 2 * k, (right + 1) * Txt.LOGO, f[0], color);
		t.scaleX = t.scaleY = k;
	}
}
