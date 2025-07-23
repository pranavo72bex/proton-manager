import { useTranslation } from 'react-i18next';

function Button({ label, onClick }) {
    const { t } = useTranslation();
    return (
        <button
            className="
                bg-[#66c0f4]
                text-[#111922]
                border border-[#23262e]
                rounded-[6px]
                px-[14px] py-[10px]
                text-[1.08rem]
                outline-none
                transition-colors transition-shadow duration-200
                shadow-[0_2px_8px_#00000022,inset_0_1px_3px_#23262e]
                cursor-pointer
                font-sans font-medium
                focus:border-[#66c0f4]
                focus:bg-[#151f2a]
                focus:shadow-[0_0_0_2px_#66c0f455,0_2px_8px_#00000022]
                hover:border-[#3a9ff3]
                hover:bg-[#151f2a]
                hover:text-[#fff]
            "
            onClick={onClick}
        >
            {t(label)}
        </button>
    );
}

export default Button;