import React, { useState, useEffect } from 'react';
import ListTile from './listtile';
import { DEST_FOLDER } from '../const'
import { GetProtonGEReleases, DownloadAndExtract } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';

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

    // Download handler
    const handleDownload = async (url) => {
        setSelectedGE(url);
        if (url) {
            try {
                const savedPath = await DownloadAndExtract(url, DEST_FOLDER);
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