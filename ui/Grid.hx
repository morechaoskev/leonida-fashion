import flash.display.Bitmap;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextFormatAlign;
import Art;
import Glass;
import Photos;
import Txt;

/** One icon of a page with its name below it, like an app on the screen of a phone. */
class Cell {
	/** What an icon is drawn on, and how large that is on the page: two lines have to fit below it. */
	static inline var ICON = 100.0;
	static inline var DRAWN = 0.96;
	static inline var TOP = 2.0;
	/** The upper sides of the name: alone, and in two lines. */
	static inline var NAME = 107.0;
	static inline var FIRST = 98.0;
	static inline var SECOND = 114.0;

	var front:Sprite;
	/** The icon and what is on it, held at its middle. */
	var icon:Sprite;
	var tile:Stamp;
	var photo:Photo;
	var glass:Bitmap;
	var over:Shape;
	var number:Word;
	var label:Word;
	var second:Word;
	var logo:Word;
	var wide:Float;
	var last = "";
	var lit = false;
	var size = 1.0;
	var push = 0.0;

	/** `x, y`: the middle of its upper side; `wide`: how far it is to the next one. */
	public function new(on:Sprite, x:Float, y:Float, wide:Float) {
		this.wide = wide;
		front = new Sprite();
		front.x = x;
		front.y = y;
		on.addChild(front);
		icon = new Sprite();
		place();
		front.addChild(icon);
		tile = new Stamp(true);
		tile.x = tile.y = -ICON / 2;
		icon.addChild(tile);
		photo = new Photo(ICON);
		photo.x = photo.y = -ICON / 2;
		icon.addChild(photo);
		glass = Art.pane("tilelight", -ICON / 2, -ICON / 2);
		glass.alpha = 0.72;
		icon.addChild(glass);
		over = new Shape();
		icon.addChild(over);
		number = Txt.strong(icon, 15, TextFormatAlign.CENTER);
		label = Txt.text(front, 15, TextFormatAlign.CENTER);
		second = Txt.text(front, 15, TextFormatAlign.CENTER);
		logo = Txt.logo(front);
		front.visible = false;
	}

	public function hide() {
		last = "";
		photo.show("");
		front.visible = false;
	}

	/** `row`: kind, icon, label, detail, mark and photo (see `wf_rows`). */
	public function show(row:String, on:Bool) {
		if (row == last && on == lit) return;
		var f = row.split("\t"), picture = f.length > 5 ? f[5] : "";
		if (last == "") size = 1;
		last = row;
		lit = on;
		front.visible = true;
		tile.show(f[1]);
		photo.show(picture);
		glass.visible = picture != "";
		over.graphics.clear();
		number.visible = false;
		if (f[4] == "1") Paint.sign(over.graphics, 41, -41);
		if (f[4] == "2") Paint.ring2(over.graphics, 41, -41);
		if (f[4].charAt(0) == "n") counted(f[4].substr(1));
		second.visible = logo.visible = false;
		label.visible = f[2].charAt(0) != "@";
		if (!label.visible) Brand.write(logo, f[2], 0, NAME + 11, wide - 14, 0.70, Paint.TEXT, true) else if (f[0] == "v") two(f[2], f[3]) else named(f[2]);
	}

	/** A number on the corner of the icon, like that of new messages. */
	function counted(n:String) {
		Txt.put(number, 0, -51, 60, n, 0xFFFFFF);
		var w = Math.max(27, number.textWidth + 16);
		number.room = w;
		number.x = 44 - w / 2;
		Paint.box(over.graphics, 44 - w / 2, -54, w, 27, 13.5, 0x000000, 0.25);
		Paint.blend(over.graphics, 44 - w / 2, -55, w, 27, 13.5, Paint.clear ? 0x3A3C46 : 0xFF5A52, 1, Paint.clear ? 0x1B1C23 : 0xF0322B, 1, true);
	}

	/** The name, in two lines if it is long. */
	function named(name:String) {
		var room = wide - 6;
		Txt.put(label, -wide / 2, NAME, wide, name, Paint.TEXT);
		if (label.textWidth <= room - 5) return;
		var words = name.split(" "), n = words.length;
		do {
			n--;
			label.text = words.slice(0, n).join(" ");
		} while (n > 1 && label.textWidth > room - 5);
		if (n == 0) return;
		label.y = FIRST;
		Txt.fit(second, -wide / 2 + 3, SECOND, room, words.slice(n).join(" "), Paint.TEXT);
	}

	/** A choice: what it is about, and what is chosen. */
	function two(name:String, value:String) {
		Txt.fit(label, -wide / 2 + 3, FIRST, wide - 6, name, Paint.TEXT);
		Txt.fit(second, -wide / 2 + 3, SECOND, wide - 6, value, Paint.MUTED);
	}

	/** The chosen one is a little larger, and swings there. It grows upwards, away from its name. */
	public function step() {
		var goal = lit ? 1.07 : 1.0;
		push = push * 0.62 + (goal - size) * 0.24;
		if (Math.abs(push) < 0.0004 && Math.abs(goal - size) < 0.001) {
			if (size == goal) return;
			push = 0;
			size = goal;
		} else size += push;
		place();
	}

	function place() {
		icon.scaleX = icon.scaleY = size * DRAWN;
		icon.y = TOP + ICON * DRAWN / 2 - (size - 1) * 38;
	}
}

/** A page of icons, and the piece of glass behind the chosen one. */
class Grid extends Sprite {
	var cells:Array<Cell> = [];
	var glide:Sprite;
	var goalX = 0.0;
	var goalY = 0.0;

	public function new() {
		super();
		glide = new Sprite();
		addChild(glide);
		var s = new Shape(), w = Fit.cellW, h = Fit.cellH;
		Paint.lens(s.graphics, -w / 2 + 5, -8, w - 10, h + 5, 30);
		glide.addChild(s);
		for (i in 0...Fit.cells) cells.push(new Cell(this, middle(i), Std.int(i / Fit.columns) * h, w));
		visible = false;
	}

	static function middle(i:Int):Float {
		return (i % Fit.columns + 0.5) * Fit.cellW;
	}

	public function fill(lines:Array<String>, selected:Int, fresh:Bool) {
		visible = lines.length > 0;
		for (i in 0...cells.length) if (i < lines.length) cells[i].show(lines[i], i == selected) else cells[i].hide();
		glide.visible = selected >= 0 && selected < lines.length;
		if (!glide.visible) return;
		goalX = middle(selected);
		goalY = Std.int(selected / Fit.columns) * Fit.cellH;
		if (fresh) {
			glide.x = goalX;
			glide.y = goalY;
		}
	}

	public function step() {
		if (!visible) return;
		var dx = goalX - glide.x, dy = goalY - glide.y;
		glide.x = Math.abs(dx) < 0.4 ? goalX : glide.x + dx * 0.42;
		glide.y = Math.abs(dy) < 0.4 ? goalY : glide.y + dy * 0.42;
		for (c in cells) c.step();
	}
}
