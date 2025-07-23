import React, { useEffect, useState } from 'react';
import { ListInstalledProtonVersions, UninstallProtonVersion } from '../../wailsjs/go/main/App';
import ListTile from './ListTile';
import Button from './Button';
import { useTranslation } from 'react-i18next';

function InstalledPanel() {
    const [installedVersions, setInstalledVersions] = useState([]);
    const { t } = useTranslation();

    useEffect(() => {
        ListInstalledProtonVersions().then(setInstalledVersions);
    }, []);

    const handleUninstall = (version) => {
        UninstallProtonVersion(version).then(() => {
            setInstalledVersions(installedVersions.filter(v => v !== version));
        });
    };

    return (
        <div className='px-[10px] py-[8px]'>
            <h2 className='text-[1.4rem] text-[#c7d5e0] font-bold mb-[4px]'>{t('installed')}</h2>
            <div className='flex flex-col gap-[4px]'>
                {installedVersions.map((version, index) => (
                    <ListTile
                        key={index}
                        leading={version}
                        trailing={
                            <Button label={t('button_uninstall')} onClick={() => handleUninstall(version)} />
                        }
                    />
                ))}
            </div>
        </div>
    );
}

export default InstalledPanel;