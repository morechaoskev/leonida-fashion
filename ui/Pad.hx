import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextFormatAlign;
import Txt;

/**
 * The buttons of a controller, the way they look on it: `~x` and a name for an Xbox one, `~p` for one of a PlayStation.
 * Names: A B X Y (a cross, a circle, a square and a triangle on a PlayStation), LB RB LT RT, R3, and D for the cross on the left.
 */
class Pad {
	static inline var ALL = "ABXY";
	static inline var HIGH = 28.0;
	static var XBOX = [0x7BE583, 0xFF7B77, 0x6FB4FF, 0xFFD35A];
	static var SONY = [0x8FBEFF, 0xFF8C98, 0xF7A0D4, 0x74E8C4];
	/** What the others are called on a PlayStation, and what R3 is called on an Xbox. */
	static var SHOULDERS = ["LB", "RB", "LT", "RT"];
	static var OTHERS = ["L1", "R1", "L2", "R2"];

	public static function is(key:String):Bool {
		return key.charAt(0) == "~";
	}

	/** Draws it with its upper left corner at `x, y`, its letters in `word`. Returns how wide it is. */
	public static function draw(g:Graphics, word:Word, key:String, x:Float, y:Float):Float {
		var sony = key.charAt(1) == "p", name = key.substr(2), at = name.length == 1 ? ALL.indexOf(name) : -1;
		word.visible = false;
		if (name == "D") return cross(g, x, y);
		if (at < 0) return cap(g, word, name, sony, x, y);
		disc(g, x, y);
		var color = Paint.clear ? 0xFFFFFF : (sony ? SONY[at] : XBOX[at]);
		if (sony) sign(g, at, x + HIGH / 2, y + HIGH / 2, color) else Txt.put(word, x, y + 3.5, HIGH, name, color);
		return HIGH;
	}

	static function disc(g:Graphics, x:Float, y:Float) {
		Paint.box(g, x, y + 1.5, HIGH, HIGH, HIGH / 2, 0x000000, 0.32);
		Paint.blend(g, x, y, HIGH, HIGH, HIGH / 2, 0x34363F, 0.96, 0x16171D, 0.96, true);
		Paint.edges(g, x, y, HIGH, HIGH, HIGH / 2, 1, 0.7, 1, 0);
	}

	/** One of those at the front, or the right stick when it is pressed. */
	static function cap(g:Graphics, word:Word, name:String, sony:Bool, x:Float, y:Float):Float {
		var at = SHOULDERS.indexOf(name), stick = name == "R3", w = stick ? 34.0 : 38.0;
		var says = stick ? (sony ? "R3" : "RS") : (sony && at >= 0 ? OTHERS[at] : name);
		Paint.box(g, x, y + 1.5, w, HIGH, stick ? 14 : 10, 0x000000, 0.32);
		Paint.blend(g, x, y, w, HIGH, stick ? 14 : 10, 0x34363F, 0.96, 0x16171D, 0.96, true);
		Paint.edges(g, x, y, w, HIGH, stick ? 14 : 10, 1, 0.7, 1, 0);
		Txt.put(word, x, y + 4.5, w, says, 0xFFFFFF);
		return w;
	}

	/** The cross for the left thumb. */
	static function cross(g:Graphics, x:Float, y:Float):Float {
		plus(g, x + HIGH / 2, y + HIGH / 2 + 1.5, 0x000000, 0.32);
		plus(g, x + HIGH / 2, y + HIGH / 2, 0xF4F5FA, 0.96);
		Paint.dot(g, x + HIGH / 2, y + HIGH / 2, 2.6, 0x3A3C46);
		return HIGH;
	}

	static function plus(g:Graphics, cx:Float, cy:Float, color:Int, alpha:Float) {
		var a = 4.6, b = 12.5, c = 11.2, d = 3.3;
		g.beginFill(color, alpha);
		g.moveTo(cx - d, cy - b);
		for (p in [[d, -b], [a, -c], [a, -a], [c, -a], [b, -d], [b, d], [c, a], [a, a], [a, c], [d, b], [-d, b], [-a, c], [-a, a], [-c, a], [-b, d], [-b, -d], [-c, -a], [-a, -a], [-a, -c]]) g.lineTo(cx + p[0], cy + p[1]);
		g.endFill();
	}

	/** The four signs of a PlayStation controller. */
	static function sign(g:Graphics, at:Int, cx:Float, cy:Float, color:Int) {
		if (at == 1) return Paint.edge(g, cx - 7, cy - 7, 14, 14, 7, 2.1, color, 1);
		if (at == 2) return Paint.edge(g, cx - 6, cy - 6, 12, 12, 1, 2.1, color, 1);
		if (at == 0) {
			bar(g, cx, cy, 1, color);
			bar(g, cx, cy, -1, color);
			return;
		}
		g.beginFill(color, 1);
		g.moveTo(cx, cy - 8);
		g.lineTo(cx + 7.6, cy + 5.2);
		g.lineTo(cx - 7.6, cy + 5.2);
		g.lineTo(cx, cy - 8);
		g.lineTo(cx, cy - 3.8);
		g.lineTo(cx - 3.9, cy + 3.1);
		g.lineTo(cx + 3.9, cy + 3.1);
		g.lineTo(cx, cy - 3.8);
		g.endFill();
	}

	/** A thin dark line from one corner to the other. */
	public static function stroke(g:Graphics, cx:Float, cy:Float, way:Float) {
		g.beginFill(Paint.INK, 0.9);
		g.moveTo(cx - way * 5, cy - 3.4);
		for (p in [[-3.4, -5], [5, 3.4], [3.4, 5], [-5, -3.4]]) g.lineTo(cx + way * p[0], cy + p[1]);
		g.endFill();
	}

	/** From one corner to the other. */
	static function bar(g:Graphics, cx:Float, cy:Float, way:Float, color:Int) {
		var a = 6.2, t = 1.5;
		g.beginFill(color, 1);
		g.moveTo(cx - way * (a + t), cy - a + t);
		g.lineTo(cx - way * (a - t), cy - a - t);
		g.lineTo(cx + way * (a + t), cy + a - t);
		g.lineTo(cx + way * (a - t), cy + a + t);
		g.endFill();
	}
}

/** Letters to choose from with a controller. */
class Board extends Sprite {
	static var ROWS = ["1234567890", "QWERTYUIOP", "ASDFGHJKL<", "ZXCVBNM_"];
	static inline var HIGH = 64.0;

	var apart = Fit.row / 10;
	var bar:Shape;
	var goalX = 0.0;
	var goalY = 0.0;
	var wide = 1;

	public function new() {
		super();
		var keys = new Shape();
		addChild(keys);
		for (r in 0...ROWS.length) for (c in 0...ROWS[r].length) back(keys.graphics, r, c);
		bar = new Shape();
		addChild(bar);
		glass(1);
		for (r in 0...ROWS.length) for (c in 0...ROWS[r].length) letter(r, c);
	}

	static function broad(r:Int, c:Int):Int {
		return ROWS[r].charAt(c) == "_" ? 3 : 1;
	}

	function back(g:Graphics, r:Int, c:Int) {
		var x = c * apart + 3, y = r * HIGH + 3, w = apart * broad(r, c) - 6;
		Paint.box(g, x, y + 1.5, w, HIGH - 8, 12, 0x000000, 0.25);
		Paint.blend(g, x, y, w, HIGH - 8, 12, 0xFFFFFF, 0.17, 0xFFFFFF, 0.09, true);
		Paint.edges(g, x, y, w, HIGH - 8, 12, 1, 0.45, 1, 0);
	}

	function letter(r:Int, c:Int) {
		var s = ROWS[r].charAt(c), x = c * apart, y = r * HIGH;
		if (s == "<") return erase(x + apart / 2, y + HIGH / 2 - 1);
		var t = s == "_" ? Txt.strong(this, 15, TextFormatAlign.CENTER) : Txt.strong(this, 23, TextFormatAlign.CENTER);
		Txt.put(t, x, y + (s == "_" ? 19 : 13), apart * broad(r, c), s == "_" ? "Space" : s, Paint.TEXT);
	}

	/** An arrow to the left with a cross in it. */
	function erase(cx:Float, cy:Float) {
		var s = new Shape(), g = s.graphics;
		addChild(s);
		g.beginFill(0xFFFFFF, 0.95);
		g.moveTo(cx - 14, cy);
		for (p in [[-6, -9], [12, -9], [14, -7], [14, 7], [12, 9], [-6, 9], [-14, 0]]) g.lineTo(cx + p[0], cy + p[1]);
		g.endFill();
		Pad.stroke(g, cx + 3, cy, 1);
		Pad.stroke(g, cx + 3, cy, -1);
	}

	/** The piece of glass over the chosen letter, `n` letters wide. */
	function glass(n:Int) {
		wide = n;
		bar.graphics.clear();
		Paint.lens(bar.graphics, 1, 1, apart * n - 2, HIGH - 4, 14);
	}

	/** `at`: which letter, from 0, ten in every row; the space takes three. */
	public function to(at:Int) {
		var r = Std.int(at / 10), c = at % 10, fresh = !visible;
		if (r == 3 && c > 7) c = 7;
		if (broad(r, c) != wide) glass(broad(r, c));
		goalX = c * apart;
		goalY = r * HIGH;
		visible = true;
		if (!fresh) return;
		bar.x = goalX;
		bar.y = goalY;
	}

	public function step() {
		if (!visible) return;
		var dx = goalX - bar.x, dy = goalY - bar.y;
		bar.x = Math.abs(dx) < 0.4 ? goalX : bar.x + dx * 0.45;
		bar.y = Math.abs(dy) < 0.4 ? goalY : bar.y + dy * 0.45;
	}
}
