import DownloadProgress from './DownloadProgress';

function Footer({ downloading, progress, setDownloading }) {
    return (
        <footer className="bg-[#23262e] h-[56px] flex items-center px-8 border-t border-[#151f2a]">
            {downloading && (
                <div className="absolute left-1/2 -translate-x-1/2 flex items-center">
                    <DownloadProgress
                        progress={progress}
                        onCancel={() => setDownloading(false)}
                    />
                </div>
            )}
        </footer>
    );
}

export default Footer;