import flash.display.Loader;
import flash.display.Sprite;
import flash.events.Event;
import flash.net.URLRequest;

/**
 * Shows one photo at a time, `size` wide and high; nothing until the game has loaded it. The mod
 * makes the textures and says their paths (`img://...`). Loaded ones wait a little for whoever
 * shows the same one next, so that a list that moves on by one row doesn't load everything again.
 */
class Photo extends Sprite {
	/** The loaded ones that nobody shows now, and since when. */
	static var free:Array<Loaded> = [];
	static var clock = 0;
	/** How many frames they wait. The mod keeps their textures for longer than that. */
	static inline var WAIT = 20;

	var size:Float;
	var now:Loaded;

	public function new(size:Float) {
		super();
		this.size = size;
	}

	public function show(path:String) {
		if (now != null && now.path == path) return;
		if (now != null) put();
		if (path == "") return;
		now = taken(path, size);
		addChild(now.loader);
	}

	function put() {
		removeChild(now.loader);
		now.since = clock;
		free.push(now);
		now = null;
	}

	static function taken(path:String, size:Float):Loaded {
		for (i in 0...free.length) if (free[i].path == path && free[i].size == size) return free.splice(i, 1)[0];
		return new Loaded(path, size);
	}

	/** Lets go of those that waited long enough, or of all. */
	public static function tidy(all:Bool) {
		clock++;
		var i = free.length;
		while (i-- > 0) if (all || clock - free[i].since > WAIT) free.splice(i, 1)[0].loader.unload();
	}
}

/** A photo from the game. */
class Loaded {
	public var path:String;
	public var size:Float;
	public var loader:Loader;
	public var since = 0;

	public function new(path:String, size:Float) {
		this.path = path;
		this.size = size;
		loader = new Loader();
		loader.contentLoaderInfo.addEventListener(Event.COMPLETE, fit);
		loader.load(new URLRequest(path));
	}

	function fit(_:Event) {
		loader.width = size;
		loader.height = size;
	}
}
