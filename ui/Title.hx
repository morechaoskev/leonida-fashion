import flash.display.GradientType;
import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.geom.Matrix;
import flash.text.TextField;
import flash.text.TextFormatAlign;
import Art;
import Panel;
import Rows;

/**
 * The name of the mod. When the menu opens its emblem springs up and the name writes itself; now and
 * then light runs along the letters. Everything is drawn once: what moves is only shown, faded and turned.
 */
class Title extends Sprite {
	static inline var WORD = "FASHION";
	/** Where the handwriting begins, and how wide its line is. */
	static inline var AT = 58.0;
	static inline var THICK = 3.9;
	/** When what happens, in frames. */
	static inline var WRITE = 5;
	static inline var WRITTEN = 32;
	static inline var CAPS = 25;
	static inline var LIGHT = 50;
	static inline var AGAIN = 290;

	var emblem:Emblem;
	var ink:Array<Shape> = [];
	var gleam:Array<Shape> = [];
	var dot:Shape;
	var caps:Array<TextField> = [];
	var chip:Shape;
	var key:TextField;
	var shown = 0;
	var clock = 0;

	public function new() {
		super();
		emblem = new Emblem();
		emblem.x = 25;
		emblem.y = 30;
		addChild(emblem);
		var word = new Sprite();
		word.x = AT;
		addChild(word);
		for (way in Logo.WAY) ink.push(piece(word, way, THICK / 2, true));
		dot = new Shape();
		dot.x = Logo.DOT_X;
		dot.y = Logo.DOT_Y;
		Paint.dot(dot.graphics, 0, 0, THICK * 0.66, Paint.VIOLET);
		word.addChild(dot);
		for (way in Logo.WAY) gleam.push(piece(word, way, THICK / 2 - 0.5, false));
		letters();
		chip = new Shape();
		addChild(chip);
		key = Txt.strong(this, 13, TextFormatAlign.CENTER);
	}

	/** A piece of the line, in the colors of the mod or in white. */
	static function piece(on:Sprite, way:Array<Float>, r:Float, ink:Bool):Shape {
		var s = new Shape(), g = s.graphics;
		if (ink) Paint.dawnFill(g, 0, 10, Logo.RIGHT, 40) else g.beginFill(0xFFFFFF, 1);
		stroke(g, way, r);
		on.addChild(s);
		return s;
	}

	/** Around a line of points, with round ends. */
	static function stroke(g:Graphics, p:Array<Float>, r:Float) {
		var n = Std.int(p.length / 2), first = true;
		for (side in 0...2) {
			for (k in 0...n) {
				var i = side == 0 ? k : n - 1 - k;
				var a = i > 0 ? i - 1 : 0, b = i < n - 1 ? i + 1 : n - 1;
				var dx = p[b * 2] - p[a * 2], dy = p[b * 2 + 1] - p[a * 2 + 1], d = Math.sqrt(dx * dx + dy * dy);
				if (side == 1) d = -d;
				dx *= r / d;
				dy *= r / d;
				if (first) g.moveTo(p[i * 2] + dy, p[i * 2 + 1] - dx) else g.lineTo(p[i * 2] + dy, p[i * 2 + 1] - dx);
				first = false;
				if (k == n - 1) cap(g, p[i * 2], p[i * 2 + 1], dx, dy);
			}
		}
		g.endFill();
	}

	/** Half a circle around the end of a line that goes along `dx, dy`. */
	static function cap(g:Graphics, x:Float, y:Float, dx:Float, dy:Float) {
		var along = [0.5, 0.866, 1.0, 0.866, 0.5, 0.0], beside = [0.866, 0.5, 0.0, -0.5, -0.866, -1.0];
		for (i in 0...6) g.lineTo(x + dx * along[i] + dy * beside[i], y + dy * along[i] - dx * beside[i]);
	}

	function letters() {
		var x = AT + Logo.RIGHT + 9;
		for (i in 0...WORD.length) {
			var t = Txt.strong(this, 17, TextFormatAlign.LEFT);
			Txt.put(t, x, 0, 40, WORD.charAt(i), Paint.TEXT);
			x += t.textWidth + 3.4;
			caps.push(t);
		}
	}

	/** The key that opens and closes the menu. */
	public function press(name:String) {
		var w = 40.0;
		if (name.length > 3) w += (name.length - 3) * 9;
		chip.graphics.clear();
		if (name != "") Hints.cap(chip.graphics, RowView.W - w, 14, w, 30);
		Txt.put(key, RowView.W - w, 19, w, name, Paint.TEXT);
	}

	/** Everything from the beginning. */
	public function begin() {
		clock = shown = 0;
		for (s in ink) s.visible = false;
		for (s in gleam) s.visible = false;
		step();
	}

	public function step() {
		clock++;
		if (clock >= LIGHT + AGAIN) clock = LIGHT;
		emblem.step(clock);
		if (clock <= WRITTEN) write();
		var t = (clock - WRITTEN + 4) / 9;
		dot.visible = t > 0;
		dot.scaleX = dot.scaleY = t <= 0 ? 0.1 : (t >= 1 ? 1 : 1 + 0.45 * Math.sin(t * 3.1416) - (1 - t) * 0.6);
		if (clock <= CAPS + 30) rise();
		if (clock >= LIGHT && clock < LIGHT + 40) shine((clock - LIGHT) / 39);
	}

	/** As much of the line as the pen has written by now. */
	function write() {
		var t = Math.max(0, (clock - WRITE) / (WRITTEN - WRITE));
		var n = Std.int(ink.length * t * (1.5 - 0.5 * t) + 0.5);
		while (shown < n && shown < ink.length) ink[shown++].visible = true;
	}

	/** The capitals come up one after another. */
	function rise() {
		for (i in 0...caps.length) {
			var t = Math.min(1, Math.max(0, (clock - CAPS - i * 2) / 10)), rest = (1 - t) * (1 - t);
			caps[i].alpha = 1 - rest;
			caps[i].y = 34.5 + rest * 12;
		}
	}

	/** Light on the line, `t` (0 to 1) of the way along it. */
	function shine(t:Float) {
		var at = t * (gleam.length + 28) - 14;
		for (i in 0...gleam.length) {
			var a = 1 - Math.abs(i - at) / 13;
			gleam[i].visible = a > 0 && t < 1;
			if (a > 0) gleam[i].alpha = a * a * 0.9;
		}
	}
}

/** A hanger on a tile like the icon of an app. It swings on its hook. */
class Emblem extends Sprite {
	static inline var SIZE = 46.0;

	var hanger:Shape;

	public function new() {
		super();
		var tile = new Shape(), g = tile.graphics, h = SIZE / 2, m = new Matrix();
		addChild(tile);
		Paint.box(g, -h - 1, -h + 2, SIZE + 2, SIZE + 1, 14, 0x000000, 0.25);
		m.createGradientBox(SIZE, SIZE, 0.7854, -h, -h);
		g.beginGradientFill(GradientType.LINEAR, [0xFF6DB6, 0xA66BFF, 0x3FA6FF], [1, 1, 1], [24, 128, 232], m);
		Paint.shape(g, -h, -h, SIZE, SIZE, 13);
		Paint.blend(g, -h, -h, SIZE, SIZE, 13, 0xFFFFFF, 0.26, 0xFFFFFF, 0, true);
		Paint.rim(g, -h + 1, -h + 1, SIZE - 2, SIZE - 2, 12, 2.5, 0.22, 0.03, 0.12);
		Paint.rim(g, -h, -h, SIZE, SIZE, 13, 1.1, 0.95, 0.28, 0.5);
		hanger = new Shape();
		hanger.y = -13;
		addChild(hanger);
		Art.draw(hanger.graphics, "emblem", -16, -4, 32, [0xFFFFFF, 0xF3ECFF, 0, 0, 0, 0x2A0F55]);
	}

	/** `clock`: frames since the menu opened. */
	public function step(clock:Int) {
		var t = Math.min(1, clock / 14), away = (1 - t) * (1 - t);
		scaleX = scaleY = t >= 1 ? 1 : 1 - away * 0.55 + Math.sin(t * 3.1416) * 0.10;
		alpha = Math.min(1, clock / 5);
		// It hangs still in the end; when light runs over the name it moves a little.
		var wide = clock < 50 ? 30.0 * Math.exp(-clock * 0.055) : 9.0 * Math.exp(-(clock - 50) * 0.045);
		var turn = clock < 50 ? clock * 0.27 : (clock - 50) * 0.21 + 1.5708;
		hanger.rotation = wide < 0.15 ? 0 : wide * Math.cos(turn);
	}
}
