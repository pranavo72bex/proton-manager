import React, { useState, useEffect } from 'react';
import ListTile from './listtile';
import { GetProtonGEReleases, DownloadAndExtract } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';

function MainPanel() {
    const { data: geReleases = [] } = useQuery({
        queryKey: ['GetProtonGEReleases'],
        queryFn: GetProtonGEReleases
    });


    const geOptions = geReleases.map(r => ({ value: r.url, label: r.version }));


    const [selectedGE, setSelectedGE] = useState(geOptions[0]?.value || '');


    useEffect(() => {
        if (geOptions.length > 0) {
            setSelectedGE(geOptions[0].value);
        }
    }, [geOptions]);

    // Download handler
    const handleDownload = async (url) => {
        setSelectedGE(url);
        if (url) {
            const destFolder = "~/.local/share/Steam/compatibilitytools.d";
            try {
                const savedPath = await DownloadAndExtract(url, destFolder);
                alert("Downloaded to: " + savedPath);
            } catch (e) {
                alert("Download failed: " + e);
            }
        }
    };

    return (
        <div>
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Proton Versions</h2>
                <ListTile
                    leading="ProtonGE"
                    dropdownOptions={geOptions}
                    selected={selectedGE}
                    onChange={handleDownload}
                />
            </div>
        </div>
    );
}

export default MainPanel;