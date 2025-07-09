import React, { useState } from 'react';
import ListTile from './listtile';
import { DEST_FOLDER } from '../const';
import { GetProtonGEReleases, DownloadAndExtract } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';
import { EventsOn } from '../../wailsjs/runtime/runtime';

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

    React.useEffect(() => {
        if (!downloading) return;
        const off = EventsOn("downloadProgress", (percent) => {
            setProgress(percent);
        });
        return () => {
            off();
        };
    }, [downloading]);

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

    return (
        <div className="main-panel">
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Proton Versions</h2>
                <ListTile
                    leading="ProtonGE"
                    dropdownOptions={geOptions}
                    selected={selectedGE}
                    onChange={handleDownload}
                />
            </div>
            {/* Progress bar at the bottom */}
            {downloading && (
                <div style={{
                    position: "absolute",
                    left: 0,
                    right: 0,
                    bottom: 0,
                    background: "#222b3a",
                    padding: 16,
                    display: "flex",
                    justifyContent: "center",
                    alignItems: "center"
                }}>
                    <progress value={progress} max="100" style={{ width: 300 }} />
                    <span style={{ marginLeft: 8, color: "#fff" }}>{progress.toFixed(1)}%</span>
                </div>
            )}
        </div>
    );
}

export default MainPanel;