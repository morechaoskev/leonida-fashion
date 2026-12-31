import flash.display.Bitmap;
import flash.display.DisplayObject;
import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import Glass;
import Txt;

/** Draws the pictures and the title. How they are written down is in make_art.py. */
class Art {
	static inline var FIRST = 35;
	static inline var BASE = 57;
	static inline var MOST = 3248;
	static inline var LETTER_A = 97;
	static inline var SHADOW = 25;
	static inline var SOLID = 18;

	/** The colors of the tiles, light and dark: pink, violet, blue, teal, green, orange, graphite, gold, red. */
	static var LIGHT = [0xFF7AB8, 0xB08BFF, 0x5FB2FF, 0x4FD6E3, 0x5FE08D, 0xFFB057, 0xA4AAC4, 0xFFD75A, 0xFF8078];
	static var DARK = [0xE8317F, 0x7A45EA, 0x2576F0, 0x0E9DB8, 0x22A85A, 0xF5741C, 0x5C6380, 0xE9A012, 0xE2373F];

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
		if (tone == SOLID) {
			solid(g, d, at + 1, end, x, y, size, colors);
		} else if (tone < SHADOW) {
			g.beginFill(colors[tone], 1);
			outline(g, d, at + 1, end, x, y, size / MOST);
		} else if (colors[5] >= 0) {
			g.beginFill(colors[5], 0.45);
			outline(g, d, at + 1, end, x, y + size * 0.045, size / MOST);
		}
		return end;
	}

	/** A symbol of one piece: its shadow, then the symbol, a little darker towards its foot. */
	static function solid(g:Graphics, d:String, from:Int, to:Int, x:Float, y:Float, size:Float, colors:Array<Int>) {
		if (colors[5] >= 0) {
			g.beginFill(colors[5], 0.28);
			outline(g, d, from, to, x, y + size * 0.045, size / MOST);
		}
		Paint.pour(g, x, y, size, size, [colors[0], colors[1]], [1, 1], [90, 255], true);
		outline(g, d, from, to, x, y, size / MOST);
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

	/** The families of colors that clothes come in, a letter each; see `TINTS` in designs.rs. */
	public static inline var TINTS = "kwgnroyebupdsc";
	public static var COLORS = [0x23212B, 0xF6F3EA, 0x8F93A3, 0x9A6B45, 0xE23B45, 0xFF8A2B, 0xFFD23F, 0x3FB56B, 0x3D7BF0, 0x9354E8, 0xFF7FC2, 0xE0B04A, 0xCBD3E2, 0x6F7C47];

	/** The tones of a thing in its own color. */
	static function cloth(c:Int):Array<Int> {
		return [Paint.mix(c, 0xFFFFFF, 0.16), Paint.mix(c, 0x000000, 0.06), Paint.mix(c, 0x000000, 0.20), Paint.mix(c, 0x000000, 0.36), Paint.mix(c, 0x000000, 0.58), 0x20222C];
	}

	/** A piece in its own color, on a white tile, or on a dark one if it is white itself. */
	static function piece(on:Sprite, key:String, at:Int) {
		var t = TINTS.indexOf(key.charAt(at + 1)), pale = t == 1 || t == 12, s = new Shape(), c = COLORS[t < 0 ? 0 : t];
		on.addChild(pane("tileshade", 0, 0));
		on.addChild(s);
		if (pale) Paint.blend(s.graphics, 0, 0, 100, 100, 23, 0x777D96, 0.96, 0x474C62, 0.96, true) else Paint.blend(s.graphics, 0, 0, 100, 100, 23, 0xFFFFFF, 0.97, 0xDFE2EC, 0.97, true);
		on.addChild(pane("tilelight", 0, 0));
		s = new Shape();
		on.addChild(s);
		draw(s.graphics, key.substr(0, at), 16, 16, 68, cloth(c));
	}

	/** A picture on its tile, 36 x 36: `name:color` for a thing, `@number` for a brand. */
	public static function button(g:Graphics, key:String) {
		var brand = key.charAt(0) == "@", at = key.indexOf(":");
		var n = brand ? 0 : Std.parseInt(key.substr(at + 1)), own = brand ? Brand.color(key) : 0;
		var light = brand ? Paint.mix(own, 0xFFFFFF, 0.30) : LIGHT[n], dark = brand ? Paint.mix(own, 0x000000, 0.06) : DARK[n];
		Paint.gel(g, 0, 0, 36, 36, 10, light, dark);
		draw(g, brand ? Brand.picture(key) : key.substr(0, at), 5.5, 5.5, 25, Paint.tones(dark));
	}

	/** The sign of a brand on the corner of a piece. */
	static function mark(on:Sprite, key:String) {
		var s = new Shape(), g = s.graphics, own = Brand.color(key), dark = Paint.mix(own, 0x000000, 0.06);
		on.addChild(s);
		Paint.box(g, 65, 66, 35, 35, 11, 0x000000, 0.30);
		if (Paint.clear) Paint.box(g, 65, 64.5, 35, 35, 11, 0x24262F, 0.94) else Paint.blend(g, 65, 64.5, 35, 35, 11, Paint.mix(own, 0xFFFFFF, 0.26), 1, dark, 1, true);
		Paint.edges(g, 65, 64.5, 35, 35, 11, 1, 0.8, 1, 0);
		draw(g, Brand.picture(key), 69.5, 69, 26, Paint.tones(dark));
	}

	/**
	 * The same as large as the icon of an app, 100 x 100, under glass. `name=letter` is a piece in its own color, and
	 * with `@number` behind it, it has the sign of that brand on its corner.
	 */
	public static function app(on:Sprite, key:String) {
		var cut = key.indexOf("="), sign = key.indexOf("@", 1);
		if (sign > 0) {
			app(on, key.substr(0, sign));
			return mark(on, key.substr(sign));
		}
		if (cut > 0) {
			if (!Paint.clear) return piece(on, key, cut);
			key = key.substr(0, cut) + ":0";
		}
		var brand = key.charAt(0) == "@", at = key.indexOf(":"), s = new Shape(), g = s.graphics;
		var n = brand ? 0 : Std.parseInt(key.substr(at + 1)), own = brand ? Brand.color(key) : 0;
		var light = brand ? Paint.mix(own, 0xFFFFFF, 0.26) : LIGHT[n], dark = brand ? Paint.mix(own, 0x000000, 0.06) : DARK[n];
		on.addChild(pane("tileshade", 0, 0));
		on.addChild(s);
		if (Paint.clear) Paint.blend(g, 0, 0, 100, 100, 23, Paint.SMOKE, 0.22, Paint.SMOKE, 0.12, true) else Paint.blend(g, 0, 0, 100, 100, 23, light, 0.96, dark, 0.96, true);
		on.addChild(pane("tilelight", 0, 0));
		s = new Shape();
		on.addChild(s);
		draw(s.graphics, brand ? Brand.picture(key) : key.substr(0, at), 19, 19, 62, Paint.tones(dark));
	}

	/** The light or the shade of a tile at `x, y`. */
	public static function pane(name:String, x:Float, y:Float):Bitmap {
		var b = new Bitmap(Glass.get(name));
		b.smoothing = true;
		b.scaleX = b.scaleY = 1 / Glass.DENSE;
		b.x = x - Glass.PAD;
		b.y = y - Glass.PAD;
		return b;
	}
}

/** Shows one picture at a time. Drawn ones are kept for whoever shows the same one next. */
class Stamp extends Sprite {
	/** The drawn ones that nobody shows now, by their key. */
	static var free:Dynamic = {};

	/** Forgets them all: the next ones are drawn in another look. */
	public static function forget() {
		free = {};
	}

	var key = "";
	var now:DisplayObject;
	/** As large as the icon of an app. */
	var big:Bool;

	public function new(big:Bool) {
		super();
		this.big = big;
	}

	public function show(k:String) {
		if (big && k != "") k = "+" + k;
		if (k == key) return;
		if (now != null) put();
		key = k;
		if (k == "") return;
		var idle:Array<DisplayObject> = Reflect.field(free, k);
		now = idle != null && idle.length > 0 ? idle.pop() : drawn(k);
		addChild(now);
	}

	function put() {
		removeChild(now);
		var idle:Array<DisplayObject> = Reflect.field(free, key);
		if (idle == null) Reflect.setField(free, key, [now]) else idle.push(now);
		now = null;
	}

	static function drawn(k:String):DisplayObject {
		if (k.charAt(0) == "+") {
			var on = new Sprite();
			Art.app(on, k.substr(1));
			return on;
		}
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

	/**
	 * Writes the name from `x` on (or on both sides of it, if `middle`), with its middle at `y`, `scale` times as
	 * large as in a list if there is `room`.
	 */
	public static function write(t:Word, key:String, x:Float, y:Float, room:Float, scale:Float, color:Int, middle:Bool) {
		var f = row(key), size = Std.parseFloat(f[3]) * scale;
		var left = Std.parseFloat(f[4]) / 1000, top = Std.parseFloat(f[5]) / 1000, right = Std.parseFloat(f[6]) / 1000, low = Std.parseFloat(f[7]) / 1000;
		size = Math.min(size, room / (right - left));
		if (middle) x -= (right - left) * size / 2;
		// Its letters are always written in one size, and the whole of it made larger or smaller.
		var k = size / Txt.LOGO;
		Txt.put(t, x - left * size - 2 * k, y - (top + low) / 2 * size - BrandData.ABOVE * size - 2 * k, (right + 1) * Txt.LOGO, f[0], color);
		t.scaleX = t.scaleY = k;
	}
}
