import React, { useState } from 'react';
import ListTile from './ListTile';
import DownloadProgress from './DownloadProgress';
import { DEST_FOLDER } from '../const';
import { GetProtonGEReleases, DownloadAndExtract } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';
import { EventsOn, EventsEmit } from '../../wailsjs/runtime/runtime';

function useDownloadProgress(downloading, setProgress, setDownloading) {
    React.useEffect(() => {
        if (!downloading) return;
        const off = EventsOn("downloadProgress", setProgress);
        const offDone = EventsOn("downloadDone", () => setDownloading(false));
        return () => {
            off();
            offDone();
        };
    }, [downloading, setProgress, setDownloading]);
}

function MainPanel() {
    const { data: geReleases = [] } = useQuery({
        queryKey: ['GetProtonGEReleases'],
        queryFn: GetProtonGEReleases
    });

    const geOptions = [
        { value: '', label: 'Proton Version' },
        ...geReleases.map(r => ({ value: r.url, label: r.version }))
    ];

    const [selectedGE, setSelectedGE] = useState('');
    const [progress, setProgress] = useState(0);
    const [downloading, setDownloading] = useState(false);

    useDownloadProgress(downloading, setProgress, setDownloading);

    const handleDownload = async (url) => {
        setSelectedGE(url);
        if (url) {
            setProgress(0);
            setDownloading(true);
            try {
                const savedPath = await DownloadAndExtract(url, DEST_FOLDER);
                alert("Downloaded to: " + savedPath);
            } catch (e) {
                alert("Download failed: " + e);
            }
            setDownloading(false);
        }
    };

    const handleCancel = () => {
        setDownloading(false);
        EventsEmit("cancelDownload");
    };

    return (
        <div className='relative h-full'>
            <div className="flex flex-col items-start px-[40px]">
                <h2 className="fontsize-[1.6rem text-[#c7d5e0] font-bold">Proton Versions</h2>
                <ListTile
                    leading="ProtonGE"
                    dropdownOptions={geOptions}
                    selected={selectedGE}
                    onChange={handleDownload}
                />
            </div>
            {downloading && <DownloadProgress progress={progress} onCancel={handleCancel} />}
        </div>
    );
}

export default MainPanel;