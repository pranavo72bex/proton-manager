import React, { useState } from 'react';
import ListTile from './ListTile';
import { DEST_FOLDER } from '../const';
import { GetProtonGEReleases, DownloadAndExtract } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';
import { EventsOn, EventsEmit } from '../../wailsjs/runtime/runtime';
import { useTranslation } from 'react-i18next';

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

function MainPanel({ progress, setProgress, downloading, setDownloading }) {

    const { t } = useTranslation();

    const { data: geReleases = [] } = useQuery({
        queryKey: ['GetProtonGEReleases'],
        queryFn: GetProtonGEReleases
    });

    const geOptions = [
        { value: '', label: t('main_proton_versions') },
        ...geReleases.map(r => ({ value: r.url, label: r.version }))
    ];

    const [selectedGE, setSelectedGE] = useState('');

    useDownloadProgress(downloading, setProgress, setDownloading);

    const handleDownload = async (url) => {
        setSelectedGE(url);
        if (url) {
            setProgress(0);
            setDownloading(true);
            try {
                const savedPath = await DownloadAndExtract(url, DEST_FOLDER);
                alert(`${t('alert_downloaded_to')}: ${savedPath}`);
            } catch (e) {
                alert(`${t('alert_download_failed')}: ${e}`);
            }
            setDownloading(false);
        }
    };

    return (
        <div className="flex flex-col items-start px-[40px]">
            <h2 className="fontsize-[1.6rem text-[#c7d5e0] font-bold">{t('main_proton_versions')}</h2>
            <ListTile
                leading="ProtonGE"
                dropdownOptions={geOptions}
                selected={selectedGE}
                onChange={handleDownload}
            />
        </div>
    );
}

export default MainPanel;