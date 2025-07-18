import React, { useEffect, useState } from 'react';
import { ListInstalledProtonVersions } from '../../wailsjs/go/main/App';

function InstalledPanel() {
    const [installedVersions, setInstalledVersions] = useState([]);

    useEffect(() => {
        ListInstalledProtonVersions().then(setInstalledVersions);
    }, []);

    return (
        <div>
            <h2>Installed</h2>
            <ul>
                {installedVersions.map((version, index) => (
                    <li key={index}>{version}</li>
                ))}
            </ul>
        </div>
    );
}

export default InstalledPanel;