import { useEffect } from "react";
import { EventsOn } from "../../wailsjs/runtime/runtime";

function useDownloadProgress(downloading, setProgress, setDownloading) {
    useEffect(() => {
        if (!downloading) return;
        const off = EventsOn("downloadProgress", setProgress);
        const offDone = EventsOn("downloadDone", () => setDownloading(false));
        return () => {
            off();
            offDone();
        };
    }, [downloading, setProgress, setDownloading]);
}

export default useDownloadProgress;