export namespace main {
	
	export class ProtonRelease {
	    flavor: string;
	    version: string;
	    url: string;
	
	    static createFrom(source: any = {}) {
	        return new ProtonRelease(source);
	    }
	
	    constructor(source: any = {}) {
	        if ('string' === typeof source) source = JSON.parse(source);
	        this.flavor = source["flavor"];
	        this.version = source["version"];
	        this.url = source["url"];
	    }
	}

}

