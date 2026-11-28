import type { Language } from './locales';

const keys = [
  'today', 'timetable', 'stats', 'settings', 'qibla', 'about', 'language',
  'searchLanguage', 'nextPrayer', 'prayerTimetable', 'viewMonth', 'prayerLocation',
  'localTime', 'pcTime', 'current', 'next', 'unavailable', 'loadingTimes', 'retry', 'day',
  'save', 'location', 'calculation', 'reminders', 'appearance', 'audio', 'advanced',
  'noLanguages', 'system', 'light', 'dark', 'theme', 'saved', 'previousMonth',
  'nextMonth', 'chooseLocation', 'colors', 'customAccent', 'gradientStart',
  'gradientEnd', 'panelGradient', 'preview',
] as const;

const desktopKeys = ['calendar', 'agenda', 'moonPhase', 'qiyam', 'endsAtFajr', 'detectLocation', 'detectingLocation'] as const;
type DesktopMessage = (typeof desktopKeys)[number];
export type Message = (typeof keys)[number] | DesktopMessage;

const desktopLabels: Record<Language, string> = {
  en: 'Calendar|Agenda|Moon phase|Qiyam|Ends at Fajr|Detect my location|Detecting location…',
  ar: 'التقويم|المواعيد|طور القمر|قيام الليل|ينتهي عند الفجر|تحديد موقعي|جارٍ تحديد الموقع…',
  bn: 'ক্যালেন্ডার|কর্মসূচি',
  de: 'Kalender|Termine|Mondphase|Qiyam|Endet bei Fadschr|Standort ermitteln|Standort wird ermittelt…',
  es: 'Calendario|Agenda|Fase lunar|Qiyam|Termina al fayr|Detectar mi ubicación|Detectando ubicación…',
  fa: 'تقویم|برنامه‌ها|گام ماه|نماز شب|پایان در اذان صبح|تشخیص موقعیت من|در حال تشخیص موقعیت…',
  fr: 'Calendrier|Agenda|Phase de la Lune|Qiyam|Se termine au fajr|Détecter ma position|Détection de la position…',
  gu: 'કૅલેન્ડર|કાર્યસૂચિ',
  hi: 'कैलेंडर|कार्यसूची',
  id: 'Kalender|Agenda|Fase bulan|Qiyam|Berakhir saat Subuh|Deteksi lokasi saya|Mendeteksi lokasi…',
  it: 'Calendario|Agenda',
  ja: 'カレンダー|予定',
  ko: '달력|일정',
  mr: 'दिनदर्शिका|कार्यसूची',
  ms: 'Kalendar|Agenda',
  nl: 'Kalender|Agenda',
  pa: 'ਕੈਲੰਡਰ|ਕਾਰਜ-ਸੂਚੀ',
  pl: 'Kalendarz|Terminarz',
  pt: 'Calendário|Agenda',
  ru: 'Календарь|Планы',
  sw: 'Kalenda|Ratiba',
  ta: 'நாட்காட்டி|நிகழ்வுகள்',
  te: 'క్యాలెండర్|కార్యసూచీ',
  th: 'ปฏิทิน|กำหนดการ',
  tr: 'Takvim|Ajanda',
  uk: 'Календар|Плани',
  ur: 'کیلنڈر|شیڈول|چاند کی حالت|قیام اللیل|فجر پر ختم|میرا مقام معلوم کریں|مقام معلوم کیا جا رہا ہے…',
  vi: 'Lịch|Lịch trình',
  'zh-CN': '日历|日程',
  'zh-TW': '日曆|行程',
};

// Each row follows the order above. Keep prayer calculation identifiers outside the catalog.
const labels: Record<Language, string> = {
  en: 'Today|Timetable|Stats|Settings|Qibla|About|Language|Search languages|Next prayer|Prayer timetable|View month|Prayer location|Local time|PC time|Current|Next|Unavailable|Loading prayer times…|Retry|Day|Save|Location|Calculation|Reminders|Appearance|Audio|Advanced|No matching languages|System|Light|Dark|Theme|Saved successfully!|Previous month|Next month|Choose a location|Colors|Custom accent|Gradient start|Gradient end|Gradient on the next-prayer panel|Preview',
  ar: 'اليوم|الجدول|الإحصاءات|الإعدادات|القبلة|حول التطبيق|اللغة|ابحث عن لغة|الصلاة القادمة|مواقيت الصلاة|عرض الشهر|موقع الصلاة|التوقيت المحلي|توقيت الجهاز|الحالية|القادمة|غير متاح|جارٍ تحميل مواقيت الصلاة…|إعادة المحاولة|اليوم|حفظ|الموقع|الحساب|التذكيرات|المظهر|الصوت|خيارات متقدمة|لم يتم العثور على لغات|النظام|فاتح|داكن|السمة|تم الحفظ!|الشهر السابق|الشهر التالي|اختر موقعًا|الألوان|لون مخصص|بداية التدرّج|نهاية التدرّج|تدرّج لوني في لوحة الصلاة القادمة|معاينة',
  bn: 'আজ|সময়সূচি|পরিসংখ্যান|সেটিংস|কিবলা|পরিচিতি|ভাষা|ভাষা খুঁজুন|পরবর্তী নামাজ|নামাজের সময়সূচি|মাস দেখুন|নামাজের স্থান|স্থানীয় সময়|কম্পিউটারের সময়|বর্তমান|পরবর্তী|উপলভ্য নয়|নামাজের সময় লোড হচ্ছে…|আবার চেষ্টা করুন|দিন|সংরক্ষণ|অবস্থান|গণনা|স্মরণিকা|চেহারা|শব্দ|উন্নত|কোনো ভাষা মেলেনি|সিস্টেম|হালকা|গাঢ়|থিম|সংরক্ষিত হয়েছে!|আগের মাস|পরের মাস|একটি স্থান বেছে নিন|রং|নিজস্ব রং|গ্রেডিয়েন্টের শুরু|গ্রেডিয়েন্টের শেষ|পরবর্তী নামাজের প্যানেলে গ্রেডিয়েন্ট|পূর্বরূপ',
  de: 'Heute|Zeitplan|Statistik|Einstellungen|Qibla|Über|Sprache|Sprachen suchen|Nächstes Gebet|Gebetszeiten|Monat anzeigen|Gebetsort|Ortszeit|PC-Zeit|Aktuell|Als Nächstes|Nicht verfügbar|Gebetszeiten werden geladen…|Erneut versuchen|Tag|Speichern|Ort|Berechnung|Erinnerungen|Darstellung|Audio|Erweitert|Keine passende Sprache|System|Hell|Dunkel|Design|Gespeichert!|Vorheriger Monat|Nächster Monat|Ort auswählen|Farben|Eigene Akzentfarbe|Beginn des Verlaufs|Ende des Verlaufs|Farbverlauf für das nächste Gebet|Vorschau',
  es: 'Hoy|Horario|Estadísticas|Ajustes|Quibla|Acerca de|Idioma|Buscar idiomas|Próxima oración|Horario de oración|Ver mes|Lugar de oración|Hora local|Hora del equipo|Actual|Siguiente|No disponible|Cargando horarios de oración…|Reintentar|Día|Guardar|Ubicación|Cálculo|Recordatorios|Apariencia|Audio|Avanzado|No se encontraron idiomas|Sistema|Claro|Oscuro|Tema|¡Guardado!|Mes anterior|Mes siguiente|Elige una ubicación|Colores|Color de acento personalizado|Inicio del degradado|Fin del degradado|Degradado en el panel de próxima oración|Vista previa',
  fa: 'امروز|جدول زمان‌ها|آمار|تنظیمات|قبله|درباره|زبان|جست‌وجوی زبان‌ها|نماز بعدی|اوقات نماز|نمایش ماه|مکان نماز|ساعت محلی|ساعت رایانه|فعلی|بعدی|در دسترس نیست|در حال بارگذاری اوقات نماز…|تلاش دوباره|روز|ذخیره|مکان|محاسبه|یادآورها|ظاهر|صدا|پیشرفته|زبانی یافت نشد|سیستم|روشن|تیره|پوسته|ذخیره شد!|ماه قبلی|ماه بعدی|مکانی انتخاب کنید|رنگ‌ها|رنگ تأکیدی دلخواه|آغاز طیف|پایان طیف|طیف رنگی در کارت نماز بعدی|پیش‌نمایش',
  fr: "Aujourd’hui|Horaires|Statistiques|Paramètres|Qibla|À propos|Langue|Rechercher des langues|Prochaine prière|Horaires des prières|Voir le mois|Lieu de prière|Heure locale|Heure du PC|En cours|Suivante|Indisponible|Chargement des horaires de prière…|Réessayer|Jour|Enregistrer|Lieu|Calcul|Rappels|Apparence|Audio|Avancé|Aucune langue correspondante|Système|Clair|Sombre|Thème|Enregistré !|Mois précédent|Mois suivant|Choisir un lieu|Couleurs|Couleur d’accent personnalisée|Début du dégradé|Fin du dégradé|Dégradé sur le panneau de la prochaine prière|Aperçu",
  gu: 'આજે|સમયપત્રક|આંકડા|સેટિંગ્સ|કિબલા|વિશે|ભાષા|ભાષાઓ શોધો|આગામી નમાઝ|નમાઝનું સમયપત્રક|મહિનો જુઓ|નમાઝનું સ્થાન|સ્થાનિક સમય|કમ્પ્યુટરનો સમય|હાલની|આગામી|ઉપલબ્ધ નથી|નમાઝના સમય લોડ થઈ રહ્યા છે…|ફરી પ્રયાસ કરો|દિવસ|સાચવો|સ્થાન|ગણતરી|યાદ અપાવનાર|દેખાવ|ઑડિયો|અદ્યતન|કોઈ ભાષા મળી નથી|સિસ્ટમ|આછો|ઘેરો|થીમ|સાચવ્યું!|પાછલો મહિનો|આગામી મહિનો|સ્થાન પસંદ કરો|રંગો|પસંદગીનો રંગ|રંગઢાળની શરૂઆત|રંગઢાળનો અંત|આગામી નમાઝની પેનલ પર રંગઢાળ|પૂર્વાવલોકન',
  hi: 'आज|समय-सारिणी|आँकड़े|सेटिंग्स|क़िबला|परिचय|भाषा|भाषा खोजें|अगली नमाज़|नमाज़ की समय-सारिणी|महीना देखें|नमाज़ का स्थान|स्थानीय समय|कंप्यूटर का समय|मौजूदा|अगली|उपलब्ध नहीं|नमाज़ का समय लोड हो रहा है…|फिर कोशिश करें|दिन|सहेजें|स्थान|गणना|रिमाइंडर|दिखावट|ऑडियो|उन्नत|कोई भाषा नहीं मिली|सिस्टम|हल्का|गहरा|थीम|सहेजा गया!|पिछला महीना|अगला महीना|स्थान चुनें|रंग|मनपसंद रंग|ग्रेडिएंट की शुरुआत|ग्रेडिएंट का अंत|अगली नमाज़ के पैनल पर ग्रेडिएंट|पूर्वावलोकन',
  id: 'Hari ini|Jadwal|Statistik|Pengaturan|Kiblat|Tentang|Bahasa|Cari bahasa|Salat berikutnya|Jadwal salat|Lihat bulan|Lokasi salat|Waktu setempat|Waktu komputer|Saat ini|Berikutnya|Tidak tersedia|Memuat jadwal salat…|Coba lagi|Hari|Simpan|Lokasi|Perhitungan|Pengingat|Tampilan|Audio|Lanjutan|Bahasa tidak ditemukan|Sistem|Terang|Gelap|Tema|Tersimpan!|Bulan sebelumnya|Bulan berikutnya|Pilih lokasi|Warna|Warna aksen kustom|Awal gradien|Akhir gradien|Gradien pada panel salat berikutnya|Pratinjau',
  it: 'Oggi|Orari|Statistiche|Impostazioni|Qibla|Informazioni|Lingua|Cerca lingue|Prossima preghiera|Orari delle preghiere|Mostra mese|Luogo di preghiera|Ora locale|Ora del PC|Attuale|Successiva|Non disponibile|Caricamento degli orari…|Riprova|Giorno|Salva|Posizione|Calcolo|Promemoria|Aspetto|Audio|Avanzate|Nessuna lingua corrispondente|Sistema|Chiaro|Scuro|Tema|Salvato!|Mese precedente|Mese successivo|Scegli una posizione|Colori|Colore di accento personalizzato|Inizio sfumatura|Fine sfumatura|Sfumatura nel pannello della prossima preghiera|Anteprima',
  ja: '今日|時間表|統計|設定|キブラ|アプリ情報|言語|言語を検索|次の礼拝|礼拝時間表|月間表示|礼拝の場所|現地時刻|PCの時刻|現在|次回|利用できません|礼拝時間を読み込み中…|再試行|日|保存|場所|計算|リマインダー|外観|音声|詳細設定|該当する言語がありません|システム|ライト|ダーク|テーマ|保存しました！|前の月|次の月|場所を選ぶ|色|カスタムアクセント|グラデーションの開始色|グラデーションの終了色|次の礼拝パネルにグラデーションを使用|プレビュー',
  ko: '오늘|시간표|통계|설정|키블라|정보|언어|언어 검색|다음 예배|예배 시간표|월간 보기|예배 위치|현지 시간|PC 시간|현재|다음|사용할 수 없음|예배 시간 불러오는 중…|다시 시도|일|저장|위치|계산|리마인더|모양|오디오|고급|일치하는 언어 없음|시스템|라이트|다크|테마|저장했습니다!|이전 달|다음 달|위치 선택|색상|사용자 지정 강조색|그라데이션 시작 색|그라데이션 끝 색|다음 예배 패널에 그라데이션 적용|미리 보기',
  mr: 'आज|वेळापत्रक|आकडेवारी|सेटिंग्ज|किबला|माहिती|भाषा|भाषा शोधा|पुढील नमाज|नमाजाचे वेळापत्रक|महिना पाहा|नमाजाचे ठिकाण|स्थानिक वेळ|संगणकाची वेळ|सध्याची|पुढील|उपलब्ध नाही|नमाजाच्या वेळा लोड होत आहेत…|पुन्हा प्रयत्न करा|दिवस|जतन करा|ठिकाण|गणना|स्मरणपत्रे|दिसणे|ध्वनी|प्रगत|जुळणारी भाषा नाही|सिस्टम|फिकट|गडद|थीम|जतन केले!|मागील महिना|पुढील महिना|ठिकाण निवडा|रंग|पसंतीचा रंग|रंगछटेची सुरुवात|रंगछटेचा शेवट|पुढील नमाजाच्या पॅनेलवर रंगछटा|पूर्वावलोकन',
  ms: 'Hari ini|Jadual|Statistik|Tetapan|Kiblat|Perihal|Bahasa|Cari bahasa|Solat seterusnya|Jadual solat|Lihat bulan|Lokasi solat|Waktu tempatan|Waktu komputer|Semasa|Seterusnya|Tidak tersedia|Memuatkan waktu solat…|Cuba lagi|Hari|Simpan|Lokasi|Pengiraan|Peringatan|Penampilan|Audio|Lanjutan|Tiada bahasa sepadan|Sistem|Cerah|Gelap|Tema|Disimpan!|Bulan sebelumnya|Bulan seterusnya|Pilih lokasi|Warna|Warna aksen tersuai|Permulaan kecerunan|Penghujung kecerunan|Kecerunan pada panel solat seterusnya|Pratonton',
  nl: 'Vandaag|Rooster|Statistieken|Instellingen|Qibla|Over|Taal|Talen zoeken|Volgend gebed|Gebedstijden|Maand bekijken|Gebedslocatie|Plaatselijke tijd|Pc-tijd|Huidig|Volgende|Niet beschikbaar|Gebedstijden laden…|Opnieuw proberen|Dag|Opslaan|Locatie|Berekening|Herinneringen|Weergave|Audio|Geavanceerd|Geen passende talen|Systeem|Licht|Donker|Thema|Opgeslagen!|Vorige maand|Volgende maand|Kies een locatie|Kleuren|Eigen accentkleur|Begin van kleurverloop|Einde van kleurverloop|Kleurverloop voor het volgende gebed|Voorbeeld',
  pa: 'ਅੱਜ|ਸਮਾਂ-ਸਾਰਣੀ|ਅੰਕੜੇ|ਸੈਟਿੰਗਾਂ|ਕਿਬਲਾ|ਜਾਣਕਾਰੀ|ਭਾਸ਼ਾ|ਭਾਸ਼ਾਵਾਂ ਲੱਭੋ|ਅਗਲੀ ਨਮਾਜ਼|ਨਮਾਜ਼ ਦੀ ਸਮਾਂ-ਸਾਰਣੀ|ਮਹੀਨਾ ਦੇਖੋ|ਨਮਾਜ਼ ਦਾ ਟਿਕਾਣਾ|ਸਥਾਨਕ ਸਮਾਂ|ਕੰਪਿਊਟਰ ਦਾ ਸਮਾਂ|ਮੌਜੂਦਾ|ਅਗਲੀ|ਉਪਲਬਧ ਨਹੀਂ|ਨਮਾਜ਼ ਦੇ ਸਮੇਂ ਲੋਡ ਹੋ ਰਹੇ ਹਨ…|ਫਿਰ ਕੋਸ਼ਿਸ਼ ਕਰੋ|ਦਿਨ|ਸੰਭਾਲੋ|ਟਿਕਾਣਾ|ਗਣਨਾ|ਯਾਦ-ਦਿਹਾਨੀਆਂ|ਦਿੱਖ|ਆਡੀਓ|ਉੱਨਤ|ਕੋਈ ਮੇਲ ਖਾਂਦੀ ਭਾਸ਼ਾ ਨਹੀਂ|ਸਿਸਟਮ|ਹਲਕਾ|ਗੂੜ੍ਹਾ|ਥੀਮ|ਸੰਭਾਲਿਆ ਗਿਆ!|ਪਿਛਲਾ ਮਹੀਨਾ|ਅਗਲਾ ਮਹੀਨਾ|ਟਿਕਾਣਾ ਚੁਣੋ|ਰੰਗ|ਆਪਣਾ ਰੰਗ|ਗ੍ਰੇਡੀਐਂਟ ਦੀ ਸ਼ੁਰੂਆਤ|ਗ੍ਰੇਡੀਐਂਟ ਦਾ ਅੰਤ|ਅਗਲੀ ਨਮਾਜ਼ ਦੇ ਪੈਨਲ ਉੱਤੇ ਗ੍ਰੇਡੀਐਂਟ|ਪੂਰਵ-ਝਲਕ',
  pl: 'Dzisiaj|Harmonogram|Statystyki|Ustawienia|Kibla|O aplikacji|Język|Szukaj języków|Następna modlitwa|Godziny modlitw|Zobacz miesiąc|Miejsce modlitwy|Czas lokalny|Czas komputera|Bieżąca|Następna|Niedostępne|Ładowanie godzin modlitw…|Spróbuj ponownie|Dzień|Zapisz|Lokalizacja|Obliczenia|Przypomnienia|Wygląd|Dźwięk|Zaawansowane|Nie znaleziono języka|Systemowy|Jasny|Ciemny|Motyw|Zapisano!|Poprzedni miesiąc|Następny miesiąc|Wybierz lokalizację|Kolory|Własny kolor akcentu|Początek gradientu|Koniec gradientu|Gradient na panelu następnej modlitwy|Podgląd',
  pt: 'Hoje|Horários|Estatísticas|Configurações|Quibla|Sobre|Idioma|Pesquisar idiomas|Próxima oração|Horários de oração|Ver mês|Local da oração|Hora local|Hora do computador|Atual|Próxima|Indisponível|Carregando horários de oração…|Tentar novamente|Dia|Salvar|Localização|Cálculo|Lembretes|Aparência|Áudio|Avançado|Nenhum idioma encontrado|Sistema|Claro|Escuro|Tema|Salvo!|Mês anterior|Próximo mês|Escolha um local|Cores|Cor de destaque personalizada|Início do degradê|Fim do degradê|Degradê no painel da próxima oração|Prévia',
  ru: 'Сегодня|Расписание|Статистика|Настройки|Кибла|О приложении|Язык|Поиск языков|Следующий намаз|Расписание намазов|Показать месяц|Место молитвы|Местное время|Время компьютера|Текущий|Следующий|Недоступно|Загрузка времени намазов…|Повторить|День|Сохранить|Местоположение|Расчёт|Напоминания|Оформление|Звук|Дополнительно|Языки не найдены|Системная|Светлая|Тёмная|Тема|Сохранено!|Предыдущий месяц|Следующий месяц|Выберите местоположение|Цвета|Свой акцентный цвет|Начало градиента|Конец градиента|Градиент на панели следующего намаза|Предпросмотр',
  sw: 'Leo|Ratiba|Takwimu|Mipangilio|Kibla|Kuhusu|Lugha|Tafuta lugha|Swala inayofuata|Ratiba ya swala|Angalia mwezi|Mahali pa swala|Saa za eneo|Saa za kompyuta|Sasa|Inayofuata|Haipatikani|Inapakia nyakati za swala…|Jaribu tena|Siku|Hifadhi|Mahali|Hesabu|Vikumbusho|Mwonekano|Sauti|Zaidi|Hakuna lugha inayolingana|Mfumo|Angavu|Giza|Mandhari|Imehifadhiwa!|Mwezi uliopita|Mwezi ujao|Chagua mahali|Rangi|Rangi maalum ya msisitizo|Mwanzo wa mpito wa rangi|Mwisho wa mpito wa rangi|Mpito wa rangi kwenye kadi ya swala inayofuata|Onyesho la awali',
  ta: 'இன்று|நேர அட்டவணை|புள்ளிவிவரங்கள்|அமைப்புகள்|கிப்லா|அறிமுகம்|மொழி|மொழிகளைத் தேடவும்|அடுத்த தொழுகை|தொழுகை நேர அட்டவணை|மாதத்தைக் காண்க|தொழுகை இடம்|உள்ளூர் நேரம்|கணினி நேரம்|தற்போதைய|அடுத்தது|கிடைக்கவில்லை|தொழுகை நேரங்கள் ஏற்றப்படுகின்றன…|மீண்டும் முயல்க|நாள்|சேமி|இடம்|கணக்கீடு|நினைவூட்டல்கள்|தோற்றம்|ஒலி|மேம்பட்டவை|பொருந்தும் மொழி இல்லை|கணினி|வெளிர்|இருள்|தீம்|சேமிக்கப்பட்டது!|முந்தைய மாதம்|அடுத்த மாதம்|ஓர் இடத்தைத் தேர்ந்தெடு|வண்ணங்கள்|விருப்ப வண்ணம்|நிறச்சாய்வு தொடக்கம்|நிறச்சாய்வு முடிவு|அடுத்த தொழுகைப் பகுதியில் நிறச்சாய்வு|முன்னோட்டம்',
  te: 'నేడు|సమయపట్టిక|గణాంకాలు|అమరికలు|ఖిబ్లా|గురించి|భాష|భాషలను వెతకండి|తదుపరి నమాజ్|నమాజ్ సమయపట్టిక|నెల చూడండి|నమాజ్ స్థానం|స్థానిక సమయం|కంప్యూటర్ సమయం|ప్రస్తుతం|తదుపరి|అందుబాటులో లేదు|నమాజ్ సమయాలను లోడ్ చేస్తున్నాం…|మళ్లీ ప్రయత్నించండి|రోజు|సేవ్ చేయండి|స్థానం|గణన|గుర్తుచూపులు|రూపం|ఆడియో|అధునాతనం|సరిపోలిన భాష లేదు|సిస్టమ్|లేత|ముదురు|థీమ్|సేవ్ అయింది!|గత నెల|తదుపరి నెల|స్థానాన్ని ఎంచుకోండి|రంగులు|అనుకూల రంగు|రంగు ప్రవణత ఆరంభం|రంగు ప్రవణత ముగింపు|తదుపరి నమాజ్ ప్యానెల్‌లో రంగు ప్రవణత|మునుజూపు',
  th: 'วันนี้|ตารางเวลา|สถิติ|การตั้งค่า|กิบละฮ์|เกี่ยวกับ|ภาษา|ค้นหาภาษา|ละหมาดครั้งถัดไป|ตารางเวลาละหมาด|ดูรายเดือน|สถานที่ละหมาด|เวลาท้องถิ่น|เวลาคอมพิวเตอร์|ปัจจุบัน|ถัดไป|ไม่พร้อมใช้งาน|กำลังโหลดเวลาละหมาด…|ลองอีกครั้ง|วัน|บันทึก|ตำแหน่ง|การคำนวณ|การเตือน|รูปลักษณ์|เสียง|ขั้นสูง|ไม่พบภาษาที่ตรงกัน|ตามระบบ|สว่าง|มืด|ธีม|บันทึกแล้ว!|เดือนก่อนหน้า|เดือนถัดไป|เลือกตำแหน่ง|สี|สีเน้นแบบกำหนดเอง|สีเริ่มต้น|สีสิ้นสุด|ไล่สีบนแผงละหมาดครั้งถัดไป|ตัวอย่าง',
  tr: 'Bugün|Vakitler|İstatistikler|Ayarlar|Kıble|Hakkında|Dil|Dil ara|Sonraki namaz|Namaz vakitleri|Ayı göster|Namaz konumu|Yerel saat|Bilgisayar saati|Şu an|Sonraki|Kullanılamıyor|Namaz vakitleri yükleniyor…|Tekrar dene|Gün|Kaydet|Konum|Hesaplama|Hatırlatıcılar|Görünüm|Ses|Gelişmiş|Eşleşen dil yok|Sistem|Açık|Koyu|Tema|Kaydedildi!|Önceki ay|Sonraki ay|Konum seçin|Renkler|Özel vurgu rengi|Geçiş başlangıcı|Geçiş bitişi|Sonraki namaz panelinde renk geçişi|Önizleme',
  uk: 'Сьогодні|Розклад|Статистика|Налаштування|Кібла|Про програму|Мова|Пошук мов|Наступний намаз|Розклад намазів|Переглянути місяць|Місце молитви|Місцевий час|Час комп’ютера|Поточний|Наступний|Недоступно|Завантаження часу намазів…|Повторити|День|Зберегти|Розташування|Обчислення|Нагадування|Вигляд|Звук|Додатково|Мов не знайдено|Системна|Світла|Темна|Тема|Збережено!|Попередній місяць|Наступний місяць|Виберіть місце|Кольори|Власний колір акценту|Початок градієнта|Кінець градієнта|Градієнт на панелі наступного намазу|Перегляд',
  ur: 'آج|اوقات نامہ|اعداد و شمار|ترتیبات|قبلہ|تعارف|زبان|زبانیں تلاش کریں|اگلی نماز|نماز کے اوقات|مہینہ دیکھیں|نماز کا مقام|مقامی وقت|کمپیوٹر کا وقت|موجودہ|اگلی|دستیاب نہیں|نماز کے اوقات لوڈ ہو رہے ہیں…|دوبارہ کوشش کریں|دن|محفوظ کریں|مقام|حساب|یاد دہانیاں|ظاہری شکل|آواز|مزید ترتیبات|کوئی زبان نہیں ملی|سسٹم|روشن|گہرا|تھیم|محفوظ ہو گیا!|گزشتہ مہینہ|اگلا مہینہ|مقام منتخب کریں|رنگ|اپنی پسند کا نمایاں رنگ|رنگوں کی آمیزش کا آغاز|رنگوں کی آمیزش کا اختتام|اگلی نماز کے پینل پر رنگوں کی آمیزش|پیش منظر',
  vi: 'Hôm nay|Lịch giờ|Thống kê|Cài đặt|Qibla|Giới thiệu|Ngôn ngữ|Tìm ngôn ngữ|Giờ cầu nguyện tiếp theo|Lịch cầu nguyện|Xem tháng|Địa điểm cầu nguyện|Giờ địa phương|Giờ máy tính|Hiện tại|Tiếp theo|Không có sẵn|Đang tải giờ cầu nguyện…|Thử lại|Ngày|Lưu|Vị trí|Tính toán|Nhắc nhở|Giao diện|Âm thanh|Nâng cao|Không tìm thấy ngôn ngữ phù hợp|Hệ thống|Sáng|Tối|Chủ đề|Đã lưu!|Tháng trước|Tháng sau|Chọn vị trí|Màu sắc|Màu nhấn tùy chỉnh|Màu đầu dải chuyển|Màu cuối dải chuyển|Dải màu trên ô giờ cầu nguyện tiếp theo|Xem trước',
  'zh-CN': '今天|时间表|统计|设置|朝向|关于|语言|搜索语言|下一次礼拜|礼拜时间表|查看本月|礼拜地点|当地时间|电脑时间|当前|下一次|暂不可用|正在加载礼拜时间…|重试|日期|保存|地点|计算|提醒|外观|音频|高级|没有匹配的语言|系统|浅色|深色|主题|已保存！|上个月|下个月|选择地点|颜色|自定义强调色|渐变起始色|渐变结束色|在下次礼拜面板中使用渐变|预览',
  'zh-TW': '今天|時間表|統計|設定|朝向|關於|語言|搜尋語言|下一次禮拜|禮拜時間表|查看本月|禮拜地點|當地時間|電腦時間|目前|下一次|無法使用|正在載入禮拜時間…|重試|日期|儲存|地點|計算|提醒|外觀|音訊|進階|找不到符合的語言|系統|淺色|深色|主題|已儲存！|上個月|下個月|選擇地點|色彩|自訂強調色|漸層起始色|漸層結束色|在下次禮拜面板使用漸層|預覽',
};

const fallback = labels.en.split('|');
const desktopFallback = desktopLabels.en.split('|');

export function translator(language: Language) {
  const current = language === 'en' ? fallback : labels[language].split('|');
  const desktop = desktopLabels[language].split('|');
  return (key: Message): string => {
    const desktopIndex = desktopKeys.indexOf(key as DesktopMessage);
    if (desktopIndex >= 0) return desktop[desktopIndex] ?? desktopFallback[desktopIndex];
    const index = keys.indexOf(key as (typeof keys)[number]);
    return current[index] ?? fallback[index];
  };
}

export const prayerKeys = ['fajr', 'sunrise', 'dhuhr', 'asr', 'maghrib', 'isha'] as const;
export type PrayerKey = (typeof prayerKeys)[number];

const prayerLabels: Partial<Record<Language, readonly string[]>> = {
  ar: ['الفجر', 'الشروق', 'الظهر', 'العصر', 'المغرب', 'العشاء'],
  fa: ['صبح', 'طلوع آفتاب', 'ظهر', 'عصر', 'مغرب', 'عشا'],
  ur: ['فجر', 'طلوعِ آفتاب', 'ظہر', 'عصر', 'مغرب', 'عشاء'],
  tr: ['Sabah', 'Güneş', 'Öğle', 'İkindi', 'Akşam', 'Yatsı'],
  id: ['Subuh', 'Terbit', 'Zuhur', 'Asar', 'Magrib', 'Isya'],
  ms: ['Subuh', 'Syuruk', 'Zohor', 'Asar', 'Maghrib', 'Isyak'],
};

export function prayerName(language: Language, name: string): string {
  const index = prayerKeys.indexOf(name.toLowerCase() as PrayerKey);
  return prayerLabels[language]?.[index] ?? name;
}
