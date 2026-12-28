import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFormatAlign;
import Art;

/** One row of the list. The highlight glides between its plate and what is written on it. */
class RowView {
	public static inline var W = 592.0;
	public static inline var H = 48.0;

	var plate:Shape;
	var front:Sprite;
	var tile:Stamp;
	var over:Shape;
	var label:TextField;
	var logo:TextField;
	var detail:TextField;
	var less:TextField;
	var more:TextField;
	var last = "";
	var lit = false;

	public function new(under:Sprite, above:Sprite, y:Float) {
		plate = new Shape();
		plate.y = y;
		under.addChild(plate);
		Paint.box(plate.graphics, 0, 0, W, H, H / 2, 0xFFFFFF, 0.045);
		Paint.edge(plate.graphics, 0, 0, W, H, H / 2, 1, 0xFFFFFF, 0.06);
		front = new Sprite();
		front.y = y;
		above.addChild(front);
		tile = new Stamp();
		tile.x = 7;
		tile.y = 6;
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
		plate.visible = front.visible = false;
	}

	/** `line`: kind, icon, label, detail and mark (see `wf_rows`). */
	public function show(line:String, on:Bool) {
		if (line == last && on == lit) return;
		last = line;
		lit = on;
		var f = line.split("\t");
		front.visible = true;
		plate.visible = f[0] != "m";
		over.graphics.clear();
		tile.show(f[1]);
		var x = f[1] == "" ? 18.0 : 56.0;
		if (f[4] != "0") x = marked(f[1] != "", f[4] == "1", x);
		var right = ending(f[0], f[3], f[4] == "1");
		name(f[2], x, right - x, f[0] == "m");
	}

	function name(text:String, x:Float, room:Float, plain:Bool) {
		var brand = text.charAt(0) == "@", color = lit ? Paint.TEXT : (plain ? Paint.SOFT : Paint.TEXT);
		label.visible = logo.visible = false;
		if (brand) Brand.write(logo, text, x, H / 2, room, 1, color) else Txt.fit(label, x, 9, room, text, color);
	}

	/** The sign of something that is worn, on its picture or before its name; hollow while it loads. */
	function marked(tile:Bool, worn:Bool, x:Float):Float {
		var g = over.graphics, cx = tile ? 41.0 : x + 7, cy = tile ? 39.0 : H / 2;
		Paint.box(g, cx - 9.5, cy - 9.5, 19, 19, 9.5, 0x16171F, 1);
		if (worn) Paint.badge(g, cx, cy) else Paint.edge(g, cx - 7, cy - 7, 14, 14, 7, 2.5, lit ? Paint.TEXT : Paint.MINT, 1);
		return tile ? x : x + 24;
	}

	/** What is at the end of the row; returns where the room for its name ends. */
	function ending(kind:String, text:String, worn:Bool):Float {
		less.visible = more.visible = detail.visible = false;
		if (kind == "0" || kind == "1") return toggle(kind == "1");
		if (kind == "v") return choice(text);
		if (kind == "b") return slider(text);
		var right = W - 18.0;
		if (kind == "s") {
			Txt.put(more, W - 36, 15, 24, "l", lit ? Paint.TEXT : 0x7E7E8C);
			right = W - 40;
		}
		if (text == "") return right;
		Txt.fit(detail, right - 230, 12, 230, text, lit ? Paint.TEXT : (worn ? Paint.MINT : Paint.MUTED));
		return right - detail.textWidth - 14;
	}

	/** One of several, between two arrows. */
	function choice(text:String):Float {
		Txt.fit(detail, 0, 12, 230, text, lit ? Paint.TEXT : Paint.SOFT);
		var w = Math.max(128, detail.textWidth + 62), x = W - 12 - w;
		Paint.box(over.graphics, x, 8, w, 32, 16, lit ? 0xFFFFFF : 0xFFFFFF, lit ? 0.5 : 0.09);
		detail.width = detail.textWidth + 5;
		detail.x = x + (w - detail.width) / 2;
		Txt.put(less, x + 5, 15, 22, "m", lit ? Paint.TEXT : Paint.PINK);
		Txt.put(more, x + w - 27, 15, 22, "l", lit ? Paint.TEXT : Paint.PINK);
		return x - 12;
	}

	/** A slider with its middle marked, and where it is. `text` is a number from -100 to 100. */
	function slider(text:String):Float {
		var at = Std.parseInt(text), g = over.graphics, w = 190.0, x = W - 72 - w, y = H / 2;
		if (at == null) at = 0;
		Paint.box(g, x, y - 3, w, 6, 3, lit ? Paint.TEXT : 0xFFFFFF, lit ? 0.22 : 0.16);
		var mid = x + w / 2, to = mid + at / 100 * (w / 2 - 10);
		if (at != 0) Paint.box(g, Math.min(mid, to), y - 3, Math.abs(to - mid), 6, 3, lit ? Paint.TEXT : Paint.PINK, 1);
		Paint.box(g, mid - 1, y - 8, 2, 16, 1, lit ? Paint.TEXT : 0xFFFFFF, lit ? 0.5 : 0.35);
		Paint.box(g, to - 10, y - 8.5, 20, 20, 10, 0x000000, 0.3);
		Paint.blend(g, to - 10, y - 10, 20, 20, 10, 0xFFFFFF, 1, 0xE4E4EC, 1, true);
		Txt.fit(detail, W - 66, 12, 52, at > 0 ? "+" + at : "" + at, lit ? Paint.TEXT : (at == 0 ? Paint.MUTED : Paint.SOFT));
		return x - 14;
	}

	function toggle(yes:Bool):Float {
		var g = over.graphics, x = W - 66, y = 10.5;
		if (yes) Paint.pour(g, x, y, 52, 27, [0x3DDC84, 0x2FC46F], [1, 1], [0, 255], false) else g.beginFill(lit ? Paint.TEXT : 0xFFFFFF, lit ? 0.35 : 0.16);
		Paint.shape(g, x, y, 52, 27, 13.5);
		Paint.blend(g, x + 3, y + 1.5, 46, 11, 5.5, 0xFFFFFF, yes ? 0.45 : 0.12, 0xFFFFFF, 0.04, true);
		var knob = yes ? x + 27.5 : x + 2.5;
		Paint.box(g, knob, y + 3.5, 22, 22, 11, 0x000000, 0.35);
		Paint.blend(g, knob, y + 2.5, 22, 22, 11, 0xFFFFFF, 1, 0xE4E4EC, 1, true);
		return x - 12;
	}
}

/** The pane of bright glass behind the highlighted row. It glides to where it belongs. */
class Glide extends Sprite {
	var goal = 0.0;
	var glow:Shape;
	var shine = 0.0;

	public function new() {
		super();
		glow = new Shape();
		addChild(glow);
		halo(glow.graphics);
		var s = new Shape();
		addChild(s);
		bubble(s.graphics);
		visible = false;
	}

	static function halo(g:Graphics) {
		for (i in 0...3) {
			var d = 2.0 + i * 2.5;
			Paint.blend(g, -d, -d, RowView.W + 2 * d, RowView.H + 2 * d, (RowView.H + 2 * d) / 2, Paint.PINK, 0.10, Paint.VIOLET, 0.10, false);
		}
	}

	static function bubble(g:Graphics) {
		var w = RowView.W, h = RowView.H;
		Paint.lens(g, 0, 0, w, h, h / 2);
	}

	public function to(y:Float, jump:Bool) {
		if (!jump && y != goal) shine = 1;
		goal = y;
		if (jump) this.y = y;
		visible = true;
	}

	public function step() {
		var d = goal - y;
		y = Math.abs(d) < 0.4 ? goal : y + d * 0.45;
		shine = shine < 0.05 ? 0 : shine * 0.9;
		glow.alpha = 0.55 + shine * 0.45;
	}
}
