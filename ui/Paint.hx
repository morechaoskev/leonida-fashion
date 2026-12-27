import flash.display.GradientType;
import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.geom.Matrix;

/**
 * Colors and shapes. Round corners are drawn as short straight lines: only `moveTo`, `lineTo` and
 * fills, which every movie of this game gets along with.
 */
class Paint {
	public static inline var TEXT = 0xF7F4FF;
	public static inline var SOFT = 0xD9D3EE;
	public static inline var MUTED = 0xA9A2C6;
	/** Text on the highlight. */
	public static inline var INK = 0x1B1036;
	public static inline var PINK = 0xFF5FB4;
	public static inline var VIOLET = 0x8B5CF6;
	public static inline var MINT = 0x7DF0B4;
	public static inline var GOLD = 0xFFD166;
	static inline var NIGHT = 0x120A30;

	/** The colors of a soap bubble, from left to right. */
	static var HOLO:Array<UInt> = [0xA8F0FF, 0xB9A7FF, 0xFF9BE0, 0xFFD6A8];
	static var EVEN = [0, 85, 170, 255];
	static var FULL = [1.0, 1.0, 1.0, 1.0];

	/** A quarter of a circle: how far along it is at each of its points. */
	static var ARC = [0.0, 0.1951, 0.3827, 0.5556, 0.7071, 0.8315, 0.9239, 0.9808, 1.0];

	/** One corner around `cx, cy`, from the point (`ax`, `ay`) to (`bx`, `by`), both one unit away. */
	static function corner(g:Graphics, cx:Float, cy:Float, ax:Float, ay:Float, bx:Float, by:Float) {
		for (i in 0...9) g.lineTo(cx + ax * ARC[8 - i] + bx * ARC[i], cy + ay * ARC[8 - i] + by * ARC[i]);
	}

	/** The way around a rounded box, starting and ending at the left end of its top edge. */
	static function around(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		corner(g, x + w - r, y + r, 0, -r, r, 0);
		corner(g, x + w - r, y + h - r, r, 0, 0, r);
		corner(g, x + r, y + h - r, 0, r, -r, 0);
		corner(g, x + r, y + r, -r, 0, 0, -r);
	}

	/** The same way backwards. */
	static function back(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		corner(g, x + r, y + r, 0, -r, -r, 0);
		corner(g, x + r, y + h - r, -r, 0, 0, r);
		corner(g, x + w - r, y + h - r, 0, r, r, 0);
		corner(g, x + w - r, y + r, r, 0, 0, -r);
		g.lineTo(x + r, y);
	}

	/** A rounded box in the color that was begun. */
	public static function shape(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		g.moveTo(x + r, y);
		around(g, x, y, w, h, r);
		g.endFill();
	}

	/** Once around outside, once back inside. */
	static function ring(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float) {
		g.moveTo(x + r, y);
		around(g, x, y, w, h, r);
		g.lineTo(x + r, y + t);
		back(g, x + t, y + t, w - 2 * t, h - 2 * t, r - t);
		g.lineTo(x + r, y);
		g.endFill();
	}

	/** Fills what is drawn next with colors side by side, or one above the other (`down`). */
	public static function pour(g:Graphics, x:Float, y:Float, w:Float, h:Float, colors:Array<UInt>, alphas:Array<Float>, at:Array<Int>, down:Bool) {
		var m = new Matrix();
		m.createGradientBox(w, h, down ? 1.5708 : 0, x, y);
		g.beginGradientFill(GradientType.LINEAR, colors, alphas, at, m);
	}

	/** A rounded box. */
	public static function box(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, color:Int, alpha:Float) {
		g.beginFill(color, alpha);
		shape(g, x, y, w, h, r);
	}

	public static function dot(g:Graphics, cx:Float, cy:Float, r:Float, color:Int) {
		box(g, cx - r, cy - r, r * 2, r * 2, r, color, 1);
	}

	/** A rounded box from one color to another. */
	public static function blend(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, c1:Int, a1:Float, c2:Int, a2:Float, down:Bool) {
		pour(g, x, y, w, h, [c1, c2], [a1, a2], [0, 255], down);
		shape(g, x, y, w, h, r);
	}

	/** A rounded box in the colors of a soap bubble. */
	public static function holo(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, down:Bool) {
		pour(g, x, y, w, h, HOLO, FULL, EVEN, down);
		shape(g, x, y, w, h, r);
	}

	/** The outline of a rounded box. */
	public static function edge(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, color:Int, alpha:Float) {
		g.beginFill(color, alpha);
		ring(g, x, y, w, h, r, t);
	}

	public static function holoEdge(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, alpha:Float) {
		pour(g, x, y, w, h, HOLO, [alpha, alpha, alpha, alpha], EVEN, false);
		ring(g, x, y, w, h, r, t);
	}

	/** The outline of a box with light from above. */
	static function rim(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, top:Float, low:Float) {
		pour(g, x, y, w, h, [0xFFFFFF, 0xFFFFFF], [top, low], [0, 255], true);
		ring(g, x, y, w, h, r, t);
	}

	public static function mix(a:Int, b:Int, t:Float):Int {
		return part(a, b, t, 16) | part(a, b, t, 8) | part(a, b, t, 0);
	}

	static function part(a:Int, b:Int, t:Float, at:Int):Int {
		var from = (a >> at) & 255, to = (b >> at) & 255;
		return Std.int(from + (to - from) * t + 0.5) << at;
	}

	/** A button of colored gel. */
	public static function gel(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, color:Int) {
		pour(g, x, y, w, h, [mix(color, 0xFFFFFF, 0.30), color, mix(color, NIGHT, 0.16), mix(color, 0xFFFFFF, 0.24)], FULL, [0, 120, 140, 255], true);
		shape(g, x, y, w, h, r);
		blend(g, x + 2, y + 1.5, w - 4, h * 0.44, Math.min(r - 1.5, h * 0.22), 0xFFFFFF, 0.55, 0xFFFFFF, 0.10, true);
		rim(g, x, y, w, h, r, 1.2, 0.60, 0.16);
	}

	/** The colors of a picture on a button: from light to dark, and its shadow. */
	public static function tones(color:Int):Array<Int> {
		return [0xFFFFFF, mix(0xFFFFFF, color, 0.17), mix(0xFFFFFF, color, 0.44), mix(color, NIGHT, 0.30), mix(color, NIGHT, 0.72), mix(color, NIGHT, 0.60)];
	}

	/** The glass every panel is made of. */
	public static function glass(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		box(g, x - 3, y - 2, w + 6, h + 8, r + 3, 0x05030D, 0.28);
		blend(g, x, y, w, h, r, 0x221A44, 0.95, 0x0B0817, 0.96, true);
		blend(g, x + 2, y + 2, w - 4, Math.min(130, h * 0.5), r - 2, 0xB98CFF, 0.16, 0xFF7AD0, 0, true);
		holoEdge(g, x, y, w, h, r, 1.6, 0.62);
	}

	/** The sign of something that is worn. */
	public static function badge(g:Graphics, cx:Float, cy:Float) {
		blend(g, cx - 8, cy - 8, 16, 16, 8, 0x8CFFC6, 1, 0x2FC98A, 1, true);
		g.beginFill(INK, 1);
		g.moveTo(cx - 4.4, cy + 0.2);
		g.lineTo(cx - 2.9, cy - 1.3);
		g.lineTo(cx - 1.0, cy + 0.6);
		g.lineTo(cx + 3.0, cy - 3.6);
		g.lineTo(cx + 4.5, cy - 2.1);
		g.lineTo(cx - 1.0, cy + 3.7);
		g.endFill();
	}

	/** A thin ring, twice `a` wide and twice `b` high. */
	public static function orbit(g:Graphics, cx:Float, cy:Float, a:Float, b:Float, t:Float, color:Int, alpha:Float) {
		g.beginFill(color, alpha);
		g.moveTo(cx + a, cy);
		for (i in 0...41) g.lineTo(cx + a * Math.cos(i * 0.15708), cy + b * Math.sin(i * 0.15708));
		for (i in 0...41) g.lineTo(cx + (a - t) * Math.cos(i * 0.15708), cy - (b - t) * Math.sin(i * 0.15708));
		g.endFill();
	}

	/** How bright a star is, `t` (0 to 1) of the way from one flash to the next. */
	public static function twinkle(t:Float):Float {
		return t < 0.5 ? Math.sin(t * 6.2832) : 0;
	}

	/** A star with four points. */
	public static function star(g:Graphics, r:Float, color:Int, alpha:Float) {
		g.beginFill(color, alpha);
		g.moveTo(0, -r);
		for (i in 0...4) ray(g, r, i);
		g.endFill();
	}

	/** From one point of the star around to the next. */
	static function ray(g:Graphics, r:Float, i:Int) {
		var x = [0.0, 1.0, 0.0, -1.0], y = [-1.0, 0.0, 1.0, 0.0], n = (i + 1) % 4;
		for (k in 1...7) {
			var t = k / 6, s = 1 - t;
			// A curve that is pulled to the middle.
			g.lineTo(r * (s * s * x[i] + t * t * x[n] + 0.10 * s * t * (x[i] + x[n])), r * (s * s * y[i] + t * t * y[n] + 0.10 * s * t * (y[i] + y[n])));
		}
	}
}
