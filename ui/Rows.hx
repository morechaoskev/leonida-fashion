import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextFormatAlign;
import Art;
import Txt;

/** One row of a page of settings. The highlight glides between the line above it and what is written on it. */
class RowView {
	static inline var ICON = 42.0;
	/** Where the names start. */
	static inline var AT = 66.0;

	var w = Fit.row;
	/** Its middle. */
	var mid:Float;
	var line:Shape;
	var front:Sprite;
	var tile:Stamp;
	var over:Shape;
	var label:Word;
	var logo:Word;
	var detail:Word;
	var less:Word;
	var more:Word;
	var last = "";
	var lit = false;

	public function new(under:Sprite, above:Sprite, y:Float, h:Float) {
		mid = h / 2;
		line = new Shape();
		line.y = y;
		under.addChild(line);
		if (y > 0) Paint.box(line.graphics, AT, -0.5, w - AT, 1, 0, 0xFFFFFF, Paint.clear ? 0.20 : 0.10);
		front = new Sprite();
		front.y = y;
		above.addChild(front);
		tile = new Stamp(false);
		tile.x = 11;
		tile.y = mid - ICON / 2;
		tile.scaleX = tile.scaleY = ICON / 36;
		front.addChild(tile);
		over = new Shape();
		front.addChild(over);
		label = Txt.text(front, 20, TextFormatAlign.LEFT);
		logo = Txt.logo(front);
		detail = Txt.text(front, 16, TextFormatAlign.RIGHT);
		less = Txt.icon(front, 14);
		more = Txt.icon(front, 14);
	}

	public function hide() {
		last = "";
		line.visible = front.visible = false;
	}

	/** `row`: kind, icon, label, detail and mark (see `wf_rows`). */
	public function show(row:String, on:Bool) {
		if (row == last && on == lit) return;
		last = row;
		lit = on;
		var f = row.split("\t");
		front.visible = line.visible = true;
		over.graphics.clear();
		tile.show(f[1]);
		var x = f[1] == "" ? 18.0 : AT;
		if (f[4] != "0") x = marked(f[1] != "", f[4] == "1", x);
		var right = ending(f[0], f[3], f[4] == "1");
		name(f[2], x, right - x, f[0] == "m");
	}

	function name(text:String, x:Float, room:Float, plain:Bool) {
		var brand = text.charAt(0) == "@", color = lit ? Paint.TEXT : (plain ? Paint.SOFT : Paint.TEXT);
		label.visible = logo.visible = false;
		if (brand) Brand.write(logo, text, x, mid, room, 1, color, false) else Txt.fit(label, x, mid - 15, room, text, color);
	}

	/** The sign of something that is worn, on its picture or before its name; hollow while it loads. */
	function marked(tile:Bool, worn:Bool, x:Float):Float {
		var g = over.graphics, cx = tile ? 50.0 : x + 7, cy = tile ? mid + 17 : mid;
		Paint.box(g, cx - 9.5, cy - 9.5, 19, 19, 9.5, 0x24252E, 1);
		if (worn) Paint.badge(g, cx, cy) else Paint.edge(g, cx - 7, cy - 7, 14, 14, 7, 2.5, lit ? Paint.TEXT : Paint.MINT, 1);
		return tile ? x : x + 24;
	}

	/** What is at the end of the row; returns where the room for its name ends. */
	function ending(kind:String, text:String, worn:Bool):Float {
		less.visible = more.visible = detail.visible = false;
		if (kind == "0" || kind == "1") return toggle(kind == "1");
		if (kind == "v") return choice(text);
		if (kind == "b") return slider(text);
		var right = w - 18.0;
		if (kind == "s") {
			Txt.put(more, w - 36, mid - 9, 24, "l", lit ? Paint.TEXT : (Paint.clear ? 0xE2E3EA : 0xA9AAB8));
			right = w - 40;
		}
		if (text == "") return right;
		Txt.fit(detail, right - 230, mid - 12, 230, text, lit ? Paint.TEXT : (worn ? Paint.MINT : Paint.MUTED));
		return right - detail.textWidth - 14;
	}

	/** One of several, between two arrows. */
	function choice(text:String):Float {
		Txt.fit(detail, 0, mid - 12, 230, text, lit ? Paint.TEXT : Paint.SOFT);
		var wide = Math.max(128, detail.textWidth + 62), x = w - 12 - wide;
		var dark = lit || Paint.clear;
		Paint.box(over.graphics, x, mid - 16, wide, 32, 16, dark ? 0x000000 : 0xFFFFFF, dark ? 0.24 : 0.09);
		detail.room = detail.textWidth + 5;
		detail.x = x + (wide - detail.room) / 2;
		Txt.put(less, x + 5, mid - 9, 22, "m", lit ? Paint.TEXT : Paint.MUTED);
		Txt.put(more, x + wide - 27, mid - 9, 22, "l", lit ? Paint.TEXT : Paint.MUTED);
		return x - 12;
	}

	/** A slider with its middle marked, and where it is. `text` is a number from -100 to 100. */
	function slider(text:String):Float {
		var at = Std.parseInt(text), g = over.graphics, long = 190.0, x = w - 72 - long, y = mid;
		if (at == null) at = 0;
		Paint.box(g, x, y - 3, long, 6, 3, lit ? Paint.TEXT : 0xFFFFFF, lit ? 0.22 : 0.16);
		var zero = x + long / 2, to = zero + at / 100 * (long / 2 - 10);
		if (at != 0) Paint.box(g, Math.min(zero, to), y - 3, Math.abs(to - zero), 6, 3, lit ? Paint.TEXT : Paint.VIOLET, 1);
		Paint.box(g, zero - 1, y - 8, 2, 16, 1, lit ? Paint.TEXT : 0xFFFFFF, lit ? 0.5 : 0.35);
		Paint.box(g, to - 10, y - 8.5, 20, 20, 10, 0x000000, 0.3);
		Paint.blend(g, to - 10, y - 10, 20, 20, 10, 0xFFFFFF, 1, 0xE4E4EC, 1, true);
		Txt.fit(detail, w - 66, mid - 12, 52, at > 0 ? "+" + at : "" + at, lit ? Paint.TEXT : (at == 0 ? Paint.MUTED : Paint.SOFT));
		return x - 14;
	}

	function toggle(yes:Bool):Float {
		var g = over.graphics, x = w - 66, y = mid - 13.5;
		if (yes) Paint.pour(g, x, y, 52, 27, Paint.clear ? [0xFFFFFF, 0xF1F1F6] : [0x3DDC84, 0x2FC46F], [1, 1], [0, 255], false) else g.beginFill(lit ? Paint.TEXT : 0xFFFFFF, lit ? 0.35 : 0.16);
		Paint.shape(g, x, y, 52, 27, 13.5);
		Paint.blend(g, x + 3, y + 1.5, 46, 11, 5.5, 0xFFFFFF, yes ? 0.45 : 0.12, 0xFFFFFF, 0.04, true);
		var knob = yes ? x + 27.5 : x + 2.5;
		Paint.box(g, knob, y + 3.5, 22, 22, 11, 0x000000, 0.35);
		if (yes && Paint.clear) Paint.blend(g, knob, y + 2.5, 22, 22, 11, 0x3A3C46, 1, 0x1B1C23, 1, true) else Paint.blend(g, knob, y + 2.5, 22, 22, 11, 0xFFFFFF, 1, 0xE4E4EC, 1, true);
		return x - 12;
	}
}

/** The pane of glass behind the highlighted row. It glides to where it belongs. */
class Glide extends Sprite {
	var goal = 0.0;
	var flash:Shape;
	var glow = 0.0;

	/** `h`: as high as the rows it is for. */
	public function new(h:Float) {
		super();
		var s = new Shape();
		addChild(s);
		Paint.lens(s.graphics, 4, 3, Fit.row - 8, h - 6, 21);
		flash = new Shape();
		addChild(flash);
		Paint.box(flash.graphics, 4, 3, Fit.row - 8, h - 6, 21, 0xFFFFFF, 0.16);
		flash.alpha = 0;
		visible = false;
	}

	public function to(y:Float, jump:Bool) {
		if (!jump && y != goal) glow = 1;
		goal = y;
		if (jump) this.y = y;
		visible = true;
	}

	public function step() {
		var d = goal - y;
		y = Math.abs(d) < 0.4 ? goal : y + d * 0.45;
		glow = glow < 0.05 ? 0 : glow * 0.82;
		flash.alpha = glow;
	}
}
